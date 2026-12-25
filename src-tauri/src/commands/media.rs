use serde::Serialize;
use tauri::{State, WebviewWindow};

use crate::{
    error::{Error, Result},
    state::AppState,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSource {
    manifest: String,
    file_id: String,
}

#[tauri::command(async)]
pub async fn resolve_media(
    window: WebviewWindow,
    state: State<'_, AppState>,
    uri: String,
) -> Result<MediaSource> {
    ensure_main_window(&window)?;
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
    let file_id = media_file_id(&body, &uri, format)
        .ok_or_else(|| Error::Other("Spotify returned no playable audio for this track".into()))?;
    if !is_hex_id(&file_id) {
        return Err(Error::Other(
            "Spotify returned an invalid media file ID".into(),
        ));
    }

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
        manifest: adapt_manifest(&manifest, &file_id, &base),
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

#[tauri::command(async)]
pub async fn fairplay_license(
    window: WebviewWindow,
    state: State<'_, AppState>,
    challenge: Vec<u8>,
) -> Result<Vec<u8>> {
    ensure_main_window(&window)?;
    if challenge.is_empty() || challenge.len() > 1_000_000 {
        return Err(Error::InvalidInput("invalid FairPlay license challenge"));
    }
    let identity = state.identity()?;
    let response = state
        .http
        .post("https://spclient.wg.spotify.com/fairplay-license/v1?assetId=hex")
        .bearer_auth(&identity.access_token)
        .header("client-token", &identity.client_token)
        .header("app-platform", "WebPlayer")
        .header("Referer", "https://open.spotify.com/")
        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
        .body(challenge)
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

fn media_file_id(response: &serde_json::Value, uri: &str, format: &str) -> Option<String> {
    let media = response.get("media")?.as_object()?;
    let entry = media.get(uri).or_else(|| {
        media.values().find(|entry| {
            entry
                .pointer("/item/track_type")
                .and_then(serde_json::Value::as_str)
                != Some("VIDEO")
        })
    })?;
    entry
        .pointer(&format!("/item/manifest/{format}"))?
        .as_array()?
        .iter()
        .find(|file| {
            file.pointer("/track_type")
                .and_then(serde_json::Value::as_str)
                .is_none_or(|kind| kind == "AUDIO")
        })?
        .get("file_id")?
        .as_str()
        .map(str::to_owned)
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
            media_file_id(&response, "spotify:track:abc", "file_ids_mp4_cbcs"),
            Some("0011aabb".into())
        );
        assert!(media_file_id(&response, "spotify:track:missing", "file_ids_mp4_cbcs").is_none());
    }

    #[test]
    fn rewrites_hls_keys_for_fairplay_and_resolves_segment_urls() {
        let base = reqwest::Url::parse("https://cdn.example/path/audio.m3u8").unwrap();
        let manifest = "#EXTM3U\n#EXT-X-KEY:METHOD=SAMPLE-AES,URI=\"widevine\"\nsegment.ts";
        let result = adapt_manifest(manifest, "AABB", &base);
        assert!(result.contains("URI=\"skd://aabb\""));
        assert!(result.contains("https://cdn.example/path/segment.ts"));
    }

    #[test]
    fn rejects_malformed_media_file_ids() {
        assert!(is_hex_id("00ff"));
        assert!(!is_hex_id("xyz"));
        assert!(!is_hex_id("abc"));
    }
}
