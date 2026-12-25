use serde::Serialize;
use std::time::{Duration, Instant, SystemTime};
use tauri::{State, WebviewWindow};

use crate::{
    error::{Error, Result},
    state::AppState,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSource {
    playlist_url: String,
    file_id: String,
}

fn retry_delay(header: Option<&str>, now: SystemTime) -> Duration {
    let delay = header.and_then(|value| {
        let value = value.trim();
        if let Ok(seconds) = value.parse::<u64>() {
            return Some(Duration::from_secs(seconds));
        }
        httpdate::parse_http_date(value)
            .ok()?
            .duration_since(now)
            .ok()
    });
    delay
        .filter(|d| !d.is_zero())
        .unwrap_or(Duration::from_secs(60))
}

// Share the license cooldown across tracks and webview reloads. Late responses
// from overlapping requests must never shorten an existing wait.
fn check_playback(state: &AppState, now: Instant, delay: Option<Duration>) -> Result<()> {
    let mut deadline = state
        .playback_retry_at
        .lock()
        .map_err(|_| Error::Other("playback state is unavailable".into()))?;
    if let Some(delay) = delay {
        let until = now
            .checked_add(delay)
            .unwrap_or_else(|| now + Duration::from_secs(60));
        *deadline = Some(deadline.unwrap_or(now).max(until));
    }
    if let Some(until) = *deadline {
        if until > now {
            let wait = until - now;
            return Err(Error::PlaybackLimited(
                wait.as_secs() + u64::from(wait.subsec_nanos() != 0),
            ));
        }
        *deadline = None;
    }
    Ok(())
}

#[tauri::command(async)]
pub async fn resolve_media(
    window: WebviewWindow,
    state: State<'_, AppState>,
    uri: String,
) -> Result<MediaSource> {
    ensure_main_window(&window)?;
    check_playback(&state, Instant::now(), None)?;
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
        .http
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
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        clear_identity(&state)?;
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
    let file_id = resolve_track_file(&body, &uri, format)?;
    let response = state
        .http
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
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        clear_identity(&state)?;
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
    let identity = state.identity()?;
    let response = state
        .http
        .get("https://spclient.wg.spotify.com/fairplay-license/v1/application-certificate")
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header("Referer", "https://open.spotify.com/")
        .send()
        .await?;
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
    check_playback(&state, Instant::now(), None)?;
    crate::debug::log("FairPlay license requested");
    if challenge.is_empty() || challenge.len() > 1_000_000 {
        return Err(Error::InvalidInput("invalid FairPlay license challenge"));
    }
    let identity = state.identity()?;
    let response = audio_license_request(&state.http, challenge)
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header("Referer", "https://open.spotify.com/")
        .send()
        .await
        .inspect_err(|_| {
            crate::debug::log("FairPlay license request failed before HTTP response")
        })?;
    crate::debug::log(&format!(
        "FairPlay license HTTP status {}",
        response.status().as_u16()
    ));
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        clear_identity(&state)?;
        return Err(Error::InvalidInput(
            "Spotify session expired; sign in again",
        ));
    }
    if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
        let header = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok());
        let delay = retry_delay(header, SystemTime::now());
        crate::debug::log(&format!("Playback limited (429), waiting {delay:?}"));
        check_playback(&state, Instant::now(), Some(delay))?;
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

fn clear_identity(state: &AppState) -> Result<()> {
    *state
        .identity
        .lock()
        .map_err(|_| Error::Other("authentication state is unavailable".into()))? = None;
    Ok(())
}

fn ensure_main_window(window: &WebviewWindow) -> Result<()> {
    if window.label() != "main" {
        return Err(Error::InvalidInput("media requests must come from SSC"));
    }
    Ok(())
}

// This endpoint is queried for one song at a time. Spotify can return a
// regional replacement under another URI alongside a separate music video.
fn resolve_track_file(response: &serde_json::Value, uri: &str, format: &str) -> Result<String> {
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
    audio_file_id(entry, format).ok_or_else(|| {
        let files = entry["item"]["manifest"][format]
            .as_array()
            .map_or(0, Vec::len);
        crate::debug::log(&format!(
            "Media lookup: no supported audio among {files} files"
        ));
        Error::TrackUnavailable("Spotify didn’t offer a compatible audio version of this track.")
    })
}

fn audio_file_id(entry: &serde_json::Value, format: &str) -> Option<String> {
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
        // Prefer 128 kbps, then the lowest available rate. Unknown rates sort last.
        .min_by_key(|(rate, _)| (*rate != 128_000, *rate))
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

    #[test]
    fn honors_retry_after_seconds_dates_and_falls_back_for_missing_values() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let date = httpdate::fmt_http_date(now + Duration::from_secs(83));
        assert_eq!(retry_delay(Some("120"), now).as_secs(), 120);
        assert_eq!(retry_delay(Some(&date), now).as_secs(), 83);
        for value in [None, Some("unknown"), Some("0")] {
            assert_eq!(retry_delay(value, now).as_secs(), 60);
        }
    }

    #[test]
    fn playback_cooldown_blocks_early_requests_without_extending_on_click() {
        let state = AppState::new();
        let now = Instant::now();
        assert!(check_playback(&state, now, None).is_ok());
        let wait = Duration::from_secs(90);
        assert!(matches!(
            check_playback(&state, now, Some(wait)),
            Err(Error::PlaybackLimited(90))
        ));
        assert!(matches!(
            check_playback(&state, now, Some(Duration::from_secs(5))),
            Err(Error::PlaybackLimited(90))
        ));
        assert!(matches!(
            check_playback(&state, now + Duration::from_millis(89_500), None),
            Err(Error::PlaybackLimited(1))
        ));
        assert!(check_playback(&state, now + wait, None).is_ok());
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
