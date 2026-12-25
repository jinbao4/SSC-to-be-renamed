use serde::Serialize;
use tauri::{State, WebviewWindow};

use crate::{
    error::{Error, Result},
    playback_limit::Stage,
    state::AppState,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSource {
    playlist_url: String,
    file_id: String,
}

#[derive(Debug, Clone, Copy, Default, serde::Deserialize)]
pub enum Quality {
    #[default]
    Automatic,
    Low,
    Normal,
    High,
}

#[tauri::command(async)]
pub async fn resolve_media(
    window: WebviewWindow,
    state: State<'_, AppState>,
    uri: String,
    quality: Option<Quality>,
) -> Result<MediaSource> {
    ensure_main_window(&window)?;
    state.playback_limit.check()?;
    let id = uri
        .strip_prefix("spotify:track:")
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()))
        .ok_or(Error::InvalidInput("only Spotify tracks can be played"))?;
    let identity = state.identity()?;

    #[cfg(target_os = "macos")]
    let format = "file_ids_mp4_cbcs";
    #[cfg(not(target_os = "macos"))]
    let format = "file_ids_mp4";

    let response = state
        .http()?
        .get(format!(
            "https://spclient.wg.spotify.com/track-playback/v1/media/spotify:track:{id}?manifestFileFormat={format}"
        ))
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header("Accept", "application/json")
        .header("Referer", "https://open.spotify.com/")
        .send()
        .await?;
    let response = state.playback_limit.observe(Stage::Media, response).await?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        state.reject(&identity)?;
        return Err(Error::InvalidInput(
            "Spotify session expired; sign in again",
        ));
    }
    if !response.status().is_success() {
        return Err(Error::Network(format!(
            "Spotify media lookup returned {}",
            response.status()
        )));
    }
    let body: serde_json::Value = response.json().await?;
    let file_id = select_track_file(&body, &uri, format, quality.unwrap_or_default())?;
    state.playback_limit.check()?;
    let response = state
        .http()?
        .get(format!(
            "https://spclient.wg.spotify.com/sneaktables/v2/hls/1/{file_id}/audio.m3u8"
        ))
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header("Accept", "application/vnd.apple.mpegurl")
        .header("Referer", "https://open.spotify.com/")
        .send()
        .await?;
    let response = state
        .playback_limit
        .observe(Stage::Manifest, response)
        .await?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        state.reject(&identity)?;
        return Err(Error::InvalidInput(
            "Spotify session expired; sign in again",
        ));
    }
    if !response.status().is_success() {
        return Err(Error::Network(format!(
            "Spotify manifest lookup returned {}",
            response.status()
        )));
    }
    let base = response.url().clone();
    let manifest = response.text().await?;
    if manifest.len() > 2_000_000 || !manifest.starts_with("#EXTM3U") {
        return Err(Error::Other(
            "Spotify returned an invalid media manifest".into(),
        ));
    }
    Ok(MediaSource {
        playlist_url: crate::playlist::serve(adapt_manifest(&manifest, &file_id, &base)).await?,
        file_id,
    })
}

#[tauri::command(async)]
pub async fn fairplay_certificate(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Vec<u8>> {
    ensure_main_window(&window)?;
    state.playback_limit.check()?;
    let identity = state.identity()?;
    let response = state
        .http()?
        .get("https://spclient.wg.spotify.com/fairplay-license/v1/application-certificate")
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header("Referer", "https://open.spotify.com/")
        .send()
        .await?;
    let response = state
        .playback_limit
        .observe(Stage::Certificate, response)
        .await?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        state.reject(&identity)?;
        return Err(Error::InvalidInput(
            "Spotify session expired. Sign in again.",
        ));
    }
    if !response.status().is_success() {
        return Err(Error::Network(format!(
            "Spotify FairPlay certificate returned {}",
            response.status()
        )));
    }
    Ok(response.bytes().await?.to_vec())
}

fn audio_license_request(client: &reqwest::Client, challenge: Vec<u8>) -> reqwest::RequestBuilder {
    client
        .post("https://spclient.wg.spotify.com/fairplay-license/v1/audio/license")
        .query(&[("assetId", "hex")])
        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
        .body(challenge)
}

#[tauri::command(async)]
pub async fn fairplay_license(
    window: WebviewWindow,
    state: State<'_, AppState>,
    challenge: Vec<u8>,
) -> Result<Vec<u8>> {
    ensure_main_window(&window)?;
    state.playback_limit.check()?;
    crate::debug::log("FairPlay license requested");
    if challenge.is_empty() || challenge.len() > 1_000_000 {
        return Err(Error::InvalidInput("invalid FairPlay license challenge"));
    }
    let identity = state.identity()?;
    let response = audio_license_request(&state.http()?, challenge)
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header("Referer", "https://open.spotify.com/")
        .send()
        .await
        .inspect_err(|_| {
            crate::debug::log("FairPlay license request failed before HTTP response")
        })?;
    let response = state
        .playback_limit
        .observe(Stage::License, response)
        .await?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        state.reject(&identity)?;
        return Err(Error::InvalidInput(
            "Spotify session expired; sign in again",
        ));
    }
    if response.status() == reqwest::StatusCode::FORBIDDEN {
        return Err(Error::Network("Spotify denied playback (403). Check whether this track plays in Spotify with the same account.".into()));
    }
    if !response.status().is_success() {
        return Err(Error::Network(format!(
            "Spotify FairPlay license returned {}",
            response.status()
        )));
    }
    Ok(response.bytes().await?.to_vec())
}

fn ensure_main_window(window: &WebviewWindow) -> Result<()> {
    if window.label() != "main" {
        return Err(Error::InvalidInput("media requests must come from SSC"));
    }
    Ok(())
}

// This endpoint is queried for one song at a time. Spotify can return a
// regional replacement under another URI alongside a separate music video.
fn select_track_file(
    response: &serde_json::Value,
    uri: &str,
    format: &str,
    quality: Quality,
) -> Result<String> {
    let media = response
        .get("media")
        .and_then(serde_json::Value::as_object)
        .ok_or_else(|| Error::Other("Spotify returned an unexpected media response.".into()))?;
    let entry = if let Some(entry) = media.get(uri) {
        entry
    } else {
        let mut alternatives = media.iter().filter(|(key, value)| {
            key.strip_prefix("spotify:track:")
                .is_some_and(|id| id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()))
                && value["item"].is_object()
                && value["item"]["track_type"] != "VIDEO"
        });
        let Some((_, entry)) = alternatives.next() else {
            crate::debug::log("Media lookup: requested track absent, no audio replacement");
            return Err(Error::TrackUnavailable(
                "Spotify did not offer this track for playback.",
            ));
        };
        if alternatives.next().is_some() {
            crate::debug::log("Media lookup: ambiguous track replacements");
            return Err(Error::TrackUnavailable(
                "Spotify returned multiple possible versions of this track.",
            ));
        }
        crate::debug::log("Media lookup: using the single regional replacement");
        entry
    };
    audio_file_id(entry, format, quality).ok_or_else(|| {
        let files = entry["item"]["manifest"][format]
            .as_array()
            .map_or(0, Vec::len);
        crate::debug::log(&format!(
            "Media lookup: no supported audio among {files} files"
        ));
        Error::TrackUnavailable("Spotify didn’t offer a compatible audio version of this track.")
    })
}

fn audio_file_id(entry: &serde_json::Value, format: &str, quality: Quality) -> Option<String> {
    if entry
        .pointer("/item/track_type")
        .and_then(|kind| kind.as_str())
        == Some("VIDEO")
    {
        return None;
    }
    entry
        .pointer(&format!("/item/manifest/{format}"))?
        .as_array()?
        .iter()
        .filter_map(|file| {
            if file
                .get("track_type")
                .and_then(|kind| kind.as_str())
                .is_some_and(|kind| !kind.is_empty() && kind != "AUDIO")
            {
                return None;
            }
            let id = file.get("file_id")?.as_str()?;
            if !is_hex_id(id) {
                return None;
            }
            let rate = file
                .get("bitrate")
                .and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok()))
                .filter(|rate| *rate > 0)
                .unwrap_or(u64::MAX);
            Some((rate, id))
        })
        // Only rank compatible renditions Spotify actually offered. Unknown rates come last.
        .min_by_key(|&(rate, _)| {
            let rank = match quality {
                Quality::Automatic | Quality::Normal => (rate != 128_000, rate),
                Quality::Low => (false, rate),
                Quality::High => (false, u64::MAX - rate),
            };
            (rate == u64::MAX, rank)
        })
        .map(|(_, id)| id.to_owned())
}

fn is_hex_id(id: &str) -> bool {
    !id.is_empty() && id.len() % 2 == 0 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn adapt_manifest(manifest: &str, file_id: &str, base: &reqwest::Url) -> String {
    manifest
        .lines()
        .map(|line| {
            if line.starts_with("#EXT-X-KEY:") {
                return format!(
                    "#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"skd://{}\",KEYFORMATVERSIONS=\"1\",KEYFORMAT=\"com.apple.streamingkeydelivery\"",
                    file_id.to_ascii_lowercase()
                );
            }
            if let Some(rest) = line.strip_prefix("#EXT-X-MAP:") {
                if let Some((before, value)) = rest.split_once("URI=\"")
                    && let Some((uri, after)) = value.split_once('"')
                    && let Ok(url) = base.join(uri)
                {
                    return format!("#EXT-X-MAP:{before}URI=\"{url}\"{after}");
                }
            }
            if line.is_empty() || line.starts_with('#') {
                return line.to_string();
            }
            base.join(line)
                .map(|url| url.to_string())
                .unwrap_or_else(|_| line.to_string())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve_track_file(response: &serde_json::Value, uri: &str, format: &str) -> Result<String> {
        select_track_file(response, uri, format, Quality::Automatic)
    }

    #[test]
    fn resolves_track_audio_and_ignores_video_entries() {
        let response = serde_json::json!({
            "media": {
                "spotify:track:abc": {
                    "item": {
                        "track_type": "AUDIO",
                        "manifest": {
                            "file_ids_mp4_cbcs": [
                                { "file_id": "0011aabb", "track_type": "AUDIO" }
                            ]
                        }
                    }
                },
                "spotify:track:video": {
                    "item": {
                        "track_type": "VIDEO",
                        "manifest": {
                            "file_ids_mp4_cbcs": [{ "file_id": "deadbeef" }]
                        }
                    }
                }
            }
        });
        assert_eq!(
            resolve_track_file(&response, "spotify:track:abc", "file_ids_mp4_cbcs").ok(),
            Some("0011aabb".into())
        );
        assert!(resolve_track_file(&response, "spotify:track:video", "file_ids_mp4_cbcs").is_err());
        assert!(
            resolve_track_file(&response, "spotify:track:missing", "file_ids_mp4_cbcs").is_err()
        );
    }

    #[test]
    fn handles_relinked_audio_without_selecting_a_video_or_guessing_between_tracks() {
        let requested = "spotify:track:0000000000000000000000";
        let audio = serde_json::json!({"item":{"track_type":"AUDIO","manifest":{
            "audio":[{"file_id":"aabb","track_type":"","bitrate":128000}]
        }}});
        let mut response = serde_json::json!({"media":{
            "spotify:track:1111111111111111111111": audio,
            "spotify:track:2222222222222222222222": {"item":{"track_type":"VIDEO"}}
        }});
        assert_eq!(
            resolve_track_file(&response, requested, "audio").unwrap(),
            "aabb"
        );
        response["media"]["spotify:track:3333333333333333333333"] = audio;
        assert!(matches!(
            resolve_track_file(&response, requested, "audio"),
            Err(Error::TrackUnavailable(_))
        ));
        response["media"][requested] = serde_json::json!({"item":{"manifest":{}}});
        assert!(matches!(
            resolve_track_file(&response, requested, "audio"),
            Err(Error::TrackUnavailable(_))
        ));
        assert!(matches!(
            resolve_track_file(&serde_json::Value::Null, requested, "audio"),
            Err(Error::Other(_))
        ));
    }

    #[test]
    fn requests_audio_license_from_the_specific_route() {
        let request = audio_license_request(&reqwest::Client::new(), vec![1, 2, 3])
            .build()
            .unwrap();
        assert_eq!(request.method(), reqwest::Method::POST);
        assert_eq!(request.url().path(), "/fairplay-license/v1/audio/license");
        assert_eq!(request.url().query(), Some("assetId=hex"));
        assert_eq!(
            request.headers()["content-type"],
            "application/octet-stream"
        );
        assert_eq!(
            request.body().unwrap().as_bytes(),
            Some([1, 2, 3].as_slice())
        );
    }

    #[test]
    fn prefers_128_kbps_over_lower_and_higher_rates() {
        let response = serde_json::json!({"media": {"spotify:track:test": {"item": {
            "manifest": {"audio": [
                {"file_id":"abcd", "bitrate":256000},
                {"file_id":"1122", "bitrate":96000},
                {"file_id":"dead", "bitrate":64000, "track_type":"VIDEO"},
                {"file_id":"invalid", "bitrate":1},
                {"file_id":"aabb", "bitrate":"128000"},
                {"file_id":"ffff"}
            ]}
        }}}});
        for (quality, id) in [
            (Quality::Low, "1122"),
            (Quality::Normal, "aabb"),
            (Quality::High, "abcd"),
        ] {
            assert_eq!(
                select_track_file(&response, "spotify:track:test", "audio", quality).unwrap(),
                id
            );
        }
        assert_eq!(
            resolve_track_file(&response, "spotify:track:test", "audio")
                .ok()
                .as_deref(),
            Some("aabb")
        );
    }

    #[test]
    fn rewrites_hls_keys_for_fairplay_and_resolves_segment_urls() {
        let base = reqwest::Url::parse("https://cdn.example/path/audio.m3u8").unwrap();
        let manifest = "#EXTM3U\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"widevine\"\n#EXT-X-MAP:URI=\"init.mp4\"\nsegment.ts";
        let result = adapt_manifest(manifest, "AABB", &base);
        assert!(result.contains("URI=\"skd://aabb\""));
        assert!(result.contains("https://cdn.example/path/segment.ts"));
        assert!(result.contains("https://cdn.example/path/init.mp4"));
    }

    #[test]
    fn rejects_malformed_media_file_ids() {
        assert!(is_hex_id("00ff"));
        assert!(!is_hex_id("xyz"));
        assert!(!is_hex_id("abc"));
    }
}
