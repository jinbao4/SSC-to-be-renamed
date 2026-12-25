use std::sync::Mutex;

use tauri::WebviewWindow;

use crate::{
    auth::Identity,
    error::{Error, Result},
    models::{NowPlaying, Track},
};

/// Shared authentication, web-player and playback state.
pub struct AppState {
    pub identity: Mutex<Option<Identity>>,
    pub web_player: Mutex<Option<WebviewWindow>>,
    pub now_playing: Mutex<Option<NowPlaying>>,
    pub http: reqwest::Client,
}

impl AppState {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("ssc/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("HTTP client");
        Self {
            identity: Mutex::new(None),
            web_player: Mutex::new(None),
            now_playing: Mutex::new(None),
            http,
        }
    }

    pub fn identity(&self) -> Result<Identity> {
        let identity = self
            .identity
            .lock()
            .map_err(|_| Error::Other("authentication state is unavailable".into()))?
            .clone()
            .filter(|identity| identity.usable())
            .ok_or(Error::InvalidInput("sign in to Spotify first"))?;
        Ok(identity)
    }

    pub fn web_player(&self) -> Result<WebviewWindow> {
        self.web_player
            .lock()
            .map_err(|_| Error::Other("Spotify player state is unavailable".into()))?
            .clone()
            .ok_or(Error::InvalidInput("open the Spotify player first"))
    }

    pub fn now_playing(&self) -> Result<Option<NowPlaying>> {
        self.now_playing
            .lock()
            .map_err(|_| Error::Other("playback state is unavailable".into()))
            .map(|state| state.clone())
    }

    pub async fn search_tracks(&self, query: &str) -> Result<Vec<Track>> {
        let identity = self.identity()?;
        if identity.client_token.is_empty() {
            return Err(Error::Other(
                "Spotify has not supplied its client token yet; try again shortly".into(),
            ));
        }
        let variables = serde_json::json!({
            "searchTerm": query,
            "offset": 0,
            "limit": 20,
            "numberOfTopResults": 20,
            "includeAudiobooks": false,
            "includePreReleases": false,
            "includeAuthors": false
        });
        let body = serde_json::json!({
            "variables": variables,
            "operationName": "searchTracks",
            "extensions": {
                "persistedQuery": {
                    "version": 1,
                    "sha256Hash": "b02683192a98dde7966b5e6655a79eeb62713eab703eda9902c932818dd52751"
                }
            }
        });

        let response = self
            .http
            .post("https://api-partner.spotify.com/pathfinder/v2/query")
            .bearer_auth(identity.access_token)
            .header("client-token", identity.client_token)
            .header("app-platform", "WebPlayer")
            .header("Accept", "application/json")
            .header("Referer", "https://open.spotify.com/")
            .header(
                reqwest::header::USER_AGENT,
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36",
            )
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/json;charset=UTF-8",
            )
            .json(&body)
            .send()
            .await?;
        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            *self
                .identity
                .lock()
                .map_err(|_| Error::Other("authentication state is unavailable".into()))? = None;
            return Err(Error::InvalidInput(
                "Spotify session expired; sign in again",
            ));
        }
        if !response.status().is_success() {
            return Err(Error::Network(format!(
                "Spotify search returned {}",
                response.status()
            )));
        }

        let response: serde_json::Value = response.json().await?;
        parse_search_tracks(&response)
    }
}

fn parse_search_tracks(response: &serde_json::Value) -> Result<Vec<Track>> {
    let items = response
        .pointer("/data/searchV2/tracksV2/items")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| Error::Other("Spotify returned an unexpected search response".into()))?;

    let mut tracks = Vec::with_capacity(items.len());
    for item in items {
        let Some(data) = item.pointer("/item/data") else {
            continue;
        };
        let Some(uri) = data.get("uri").and_then(serde_json::Value::as_str) else {
            continue;
        };
        if !uri.starts_with("spotify:track:") {
            continue;
        }
        let Some(title) = data
            .get("name")
            .and_then(serde_json::Value::as_str)
            .filter(|title| !title.trim().is_empty())
        else {
            continue;
        };
        let artists = data
            .pointer("/artists/items")
            .and_then(serde_json::Value::as_array)
            .map(|artists| {
                artists
                    .iter()
                    .filter_map(|artist| {
                        artist
                            .pointer("/profile/name")
                            .and_then(serde_json::Value::as_str)
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let album = data
            .pointer("/albumOfTrack/name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let duration_ms = data
            .pointer("/duration/totalMilliseconds")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or_default();
        let artwork = data
            .pointer("/albumOfTrack/coverArt/sources")
            .and_then(serde_json::Value::as_array)
            .and_then(|sources| sources.first())
            .and_then(|source| source.get("url"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        tracks.push(Track {
            uri: uri.to_string(),
            title: title.to_string(),
            artist: artists,
            album: album.to_string(),
            duration_ms,
            artwork,
        });
    }
    Ok(tracks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_track_results_and_skips_episodes_and_missing_titles() {
        let response = serde_json::json!({
            "data": {
                "searchV2": {
                    "tracksV2": {
                        "items": [
                            { "item": { "data": {
                                "uri": "spotify:track:abc123",
                                "name": "Song",
                                "artists": { "items": [
                                    { "profile": { "name": "Singer" } }
                                ] },
                                "albumOfTrack": {
                                    "name": "Record",
                                    "coverArt": { "sources": [{ "url": "https://img.example/cover" }] }
                                },
                                "duration": { "totalMilliseconds": 120000 }
                            } } },
                            { "item": { "data": {
                                "uri": "spotify:episode:xyz",
                                "name": "Podcast"
                            } } },
                            { "item": { "data": {
                                "uri": "spotify:track:missing-title"
                            } } }
                        ]
                    }
                }
            }
        });
        let tracks = parse_search_tracks(&response).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].uri, "spotify:track:abc123");
        assert_eq!(tracks[0].artist, "Singer");
        assert_eq!(tracks[0].duration_ms, 120_000);
    }
}
