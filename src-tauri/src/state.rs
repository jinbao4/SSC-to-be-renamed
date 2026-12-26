use std::sync::Mutex;

use tauri::WebviewWindow;

use crate::{
    auth::Identity,
    error::{Error, Result},
    models::{Link, NowPlaying, Track},
};

/// Shared authentication, web-player and playback state.
pub struct AppState {
    session: Mutex<crate::session::Session>,
    pub web_player: Mutex<Option<WebviewWindow>>,
    pub now_playing: Mutex<Option<NowPlaying>>,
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
                Error::Other("Marble just signed in again. Please try that once more.".into())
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

pub(crate) fn catalog_uri(uri: &str, prefix: &str) -> bool {
    uri.strip_prefix(prefix).is_some_and(|id| {
        !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric())
    })
}

pub(crate) fn artwork(image: &serde_json::Value, target: u64) -> Option<String> {
    image["sources"]
        .as_array()?
        .iter()
        .filter_map(|source| {
            let url = source["url"].as_str()?.trim();
            let width = source["width"].as_u64().unwrap_or(0);
            url.starts_with("https://").then_some((width, url))
        })
        .min_by_key(|(width, _)| (*width < target, width.abs_diff(target)))
        .map(|(_, url)| url.to_owned())
}

// Keep credited names even when a particular artist has no page.
pub(crate) fn credits(data: &serde_json::Value) -> (String, Vec<Link>) {
    let mut names = Vec::new();
    let mut links = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for item in data["artists"]["items"].as_array().into_iter().flatten() {
        let Some(name) = item["profile"]["name"]
            .as_str()
            .or_else(|| item["name"].as_str())
            .map(str::trim)
            .filter(|n| !n.is_empty())
        else {
            continue;
        };
        if let Some(uri) = item["uri"]
            .as_str()
            .filter(|uri| catalog_uri(uri, "spotify:artist:"))
        {
            if !seen.insert(uri) {
                continue;
            }
            links.push(Link {
                uri: uri.to_string(),
                name: name.to_string(),
            });
        }
        names.push(name);
    }
    (names.join(", "), links)
}

pub(crate) fn parse_track(data: &serde_json::Value) -> Option<Track> {
    let uri = data["uri"].as_str()?;
    if !catalog_uri(uri, "spotify:track:") || data["playability"]["playable"] == false {
        return None;
    }
    let title = data["name"].as_str()?.trim();
    if title.is_empty() {
        return None;
    }
    let (artist, artists) = credits(data);
    let album_uri = data["albumOfTrack"]["uri"]
        .as_str()
        .filter(|uri| catalog_uri(uri, "spotify:album:"))
        .map(str::to_owned);
    let album = data
        .pointer("/albumOfTrack/name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    let duration_ms = data
        .pointer("/duration/totalMilliseconds")
        .or_else(|| data.pointer("/trackDuration/totalMilliseconds"))
        .and_then(serde_json::Value::as_u64)
        .unwrap_or_default();
    let artwork = artwork(&data["albumOfTrack"]["coverArt"], 300);
    Some(Track {
        uri: uri.to_owned(),
        title: title.to_string(),
        artist,
        album: album.to_string(),
        duration_ms,
        artwork,
        explicit: data
            .pointer("/contentRating/label")
            .and_then(|v| v.as_str())
            .is_some_and(|label| label.eq_ignore_ascii_case("EXPLICIT"))
            || data["explicit"].as_bool() == Some(true),
        artists,
        album_uri,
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
                                    { "uri": "spotify:artist:a", "profile": { "name": "Singer" } },
                                    { "uri": "spotify:artist:a", "profile": { "name": "Singer" } },
                                    { "uri": "spotify:artist:b", "profile": { "name": "Guest" } }
                                ] },
                                "albumOfTrack": {
                                    "uri": "spotify:album:r", "name": "Record",
                                    "coverArt": { "sources": [{ "url": "https://img.example/cover" }] }
                                },
                                "duration": { "totalMilliseconds": 120000 }
                            } } },
                            { "item": { "data": {
                                "uri": "spotify:episode:xyz",
                                "name": "Podcast"
                            } } },
                            { "item": { "data": {
                                "uri": "spotify:track:missingtitle"
                            } } }
                        ]
                    }
                }
            }
        });
        let tracks = parse_search_tracks(&response).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].uri, "spotify:track:abc123");
        assert_eq!(tracks[0].artist, "Singer, Guest");
        assert_eq!(tracks[0].artists.len(), 2);
        assert_eq!(tracks[0].artists[1].uri, "spotify:artist:b");
        assert_eq!(tracks[0].album_uri.as_deref(), Some("spotify:album:r"));
        assert_eq!(tracks[0].duration_ms, 120_000);
    }
}
