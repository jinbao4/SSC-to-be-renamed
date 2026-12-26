use std::sync::{Mutex, atomic::AtomicBool};

use tauri::WebviewWindow;

use crate::{
    auth::Identity,
    error::{Error, Result},
    models::{NowPlaying, Track},
};

/// Shared authentication, web-player and playback state.
pub struct AppState {
    session: Mutex<crate::session::Session>,
    pub web_player: Mutex<Option<WebviewWindow>>,
    pub now_playing: Mutex<Option<NowPlaying>>,
    pub spotify_playback_capture: AtomicBool,
    pub playback_limit: crate::playback_limit::PlaybackLimit,
    pub network: Mutex<crate::commands::settings::Network>,
}

impl AppState {
    pub fn http(&self) -> Result<reqwest::Client> {
        self.network
            .lock()
            .map(|network| network.client.clone())
            .map_err(|_| Error::Other("Network settings unavailable".into()))
    }

    pub fn new(cooldown: Option<std::path::PathBuf>, config: Option<std::path::PathBuf>) -> Self {
        Self {
            session: Mutex::default(),
            web_player: Mutex::new(None),
            now_playing: Mutex::new(None),
            spotify_playback_capture: AtomicBool::new(true),
            playback_limit: crate::playback_limit::PlaybackLimit::new(cooldown),
            network: Mutex::new(crate::commands::settings::Network::load(config)),
        }
    }

    pub fn session(&self) -> Result<std::sync::MutexGuard<'_, crate::session::Session>> {
        self.session
            .lock()
            .map_err(|_| Error::Other("Authentication state is unavailable.".into()))
    }

    pub fn identity(&self) -> Result<Identity> {
        match self.session()?.current.as_ref() {
            Some(identity) if identity.usable() => Ok(identity.clone()),
            Some(_) => Err(Error::SessionEnded(
                "Spotify session ended. Sign in again to continue.",
            )),
            None => Err(Error::InvalidInput("Sign in to Spotify first.")),
        }
    }

    // Return a distinct IPC error only for a 401 that actually ended the
    // current session. Late responses cannot force another account to sign in.
    pub fn unauthorized(&self, identity: &Identity) -> Error {
        let mut session = match self.session() {
            Ok(session) => session,
            Err(error) => return error,
        };
        match session.rejected(&crate::session::SystemVault, identity) {
            Ok(true) => {
                self.playback_limit
                    .event(crate::playback_limit::Event::Unauthorized);
                Error::SessionEnded("Spotify session ended. Sign in again to continue.")
            }
            // Another request already noticed, or a newer sign-in has replaced this one.
            Ok(false) if session.current.is_none() => {
                Error::SessionEnded("Spotify session ended. Sign in again to continue.")
            }
            Ok(false) => {
                Error::Other("SSC just signed in again. Please try that once more.".into())
            }
            Err(error) => error,
        }
    }

    pub fn now_playing(&self) -> Result<Option<NowPlaying>> {
        self.now_playing
            .lock()
            .map_err(|_| Error::Other("playback state is unavailable".into()))
            .map(|state| state.clone())
    }

    pub async fn search_tracks(&self, query: &str) -> Result<Vec<Track>> {
        let variables = serde_json::json!({
            "searchTerm": query,
            "offset": 0,
            "limit": 20,
            "numberOfTopResults": 20,
            "includeAudiobooks": false,
            "includePreReleases": false,
            "includeAuthors": false
        });
        let response = self
            .pathfinder(
                "searchTracks",
                "b02683192a98dde7966b5e6655a79eeb62713eab703eda9902c932818dd52751",
                variables,
            )
            .await?;
        parse_search_tracks(&response)
    }

    pub async fn pathfinder(
        &self,
        operation: &str,
        hash: &str,
        variables: serde_json::Value,
    ) -> Result<serde_json::Value> {
        self.pathfinder_as(&self.identity()?, operation, hash, variables)
            .await
    }

    pub async fn pathfinder_as(
        &self,
        identity: &Identity,
        operation: &str,
        hash: &str,
        variables: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let body = serde_json::json!({
            "variables": variables,
            "operationName": operation,
            "extensions": {
                "persistedQuery": {
                    "version": 1,
                    "sha256Hash": hash
                }
            }
        });

        let response = self
            .http()?
            .post("https://api-partner.spotify.com/pathfinder/v2/query")
            .bearer_auth(&identity.access_token)
            .header("client-token", &identity.client_token)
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
            return Err(self.unauthorized(identity));
        }
        if !response.status().is_success() {
            return Err(Error::Network(format!(
                "Spotify {operation} returned {}",
                response.status()
            )));
        }

        Ok(response.json().await?)
    }
}

fn parse_search_tracks(response: &serde_json::Value) -> Result<Vec<Track>> {
    let items = response
        .pointer("/data/searchV2/tracksV2/items")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| Error::Other("Spotify returned an unexpected search response".into()))?;

    let mut tracks: Vec<_> = items
        .iter()
        .filter_map(|item| parse_track(&item["item"]["data"]))
        .collect();
    // Rank versions of the same song within their existing search slots.
    // Never substitute IDs in playlists or change the order of unrelated songs.
    for i in 0..tracks.len() {
        if tracks[i].explicit || tracks[i].artist.is_empty() {
            continue;
        }
        if let Some(j) = (i + 1..tracks.len()).find(|&j| {
            tracks[j].explicit
                && tracks[j].title.eq_ignore_ascii_case(&tracks[i].title)
                && tracks[j].artist.eq_ignore_ascii_case(&tracks[i].artist)
        }) {
            tracks.swap(i, j);
        }
    }
    Ok(tracks)
}

pub(crate) fn parse_track(data: &serde_json::Value) -> Option<Track> {
    let uri = data["uri"].as_str()?.strip_prefix("spotify:track:")?;
    if uri.is_empty() || !uri.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let title = data["name"].as_str().filter(|v| !v.trim().is_empty())?;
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
        .or_else(|| data.pointer("/trackDuration/totalMilliseconds"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or_default();
    let artwork = data
        .pointer("/albumOfTrack/coverArt/sources")
        .and_then(serde_json::Value::as_array)
        .and_then(|sources| sources.first())
        .and_then(|source| source.get("url"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    Some(Track {
        uri: format!("spotify:track:{uri}"),
        title: title.to_string(),
        artist: artists,
        album: album.to_string(),
        duration_ms,
        artwork,
        explicit: data
            .pointer("/contentRating/label")
            .and_then(|v| v.as_str())
            .is_some_and(|label| label.eq_ignore_ascii_case("EXPLICIT"))
            || data["explicit"].as_bool() == Some(true),
        // TODO: your code here. Fill these in to make artist and album names clickable.
        artists: Vec::new(),
        album_uri: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_versions_and_prefers_explicit_only_for_the_same_song_in_search() {
        let item = |id: &str, artist: &str, label: &str| {
            serde_json::json!({"item":{"data":{
                "uri":format!("spotify:track:{id}"), "name":"Song",
                "artists":{"items":[{"profile":{"name":artist}}]},
                "contentRating":{"label":label}
            }}})
        };
        let clean = item("clean", "Singer", "NONE");
        let other = item("other", "Another", "EXPLICIT");
        let explicit = item("explicit", "Singer", "EXPLICIT");
        assert!(!parse_track(&clean["item"]["data"]).unwrap().explicit);
        let response = serde_json::json!({"data":{"searchV2":{"tracksV2":{
            "items":[clean,other,explicit]
        }}}});
        let result = parse_search_tracks(&response).unwrap();
        assert_eq!(result[0].uri, "spotify:track:explicit");
        assert!(result[0].explicit);
        assert_eq!(result[1].uri, "spotify:track:other");
        assert_eq!(result[2].uri, "spotify:track:clean");
    }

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
