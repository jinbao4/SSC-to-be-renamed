//! Shows and episodes use distinct identifiers and never enter the music queue.
use crate::{
    error::{Error, Result},
    state::{AppState, artwork, catalog_uri},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use tauri::State;

const SEARCH: &str = "0195d9f61b43606d490bca64c3456e3593528cea6cc05c7e822c7c42beed0f4e";
const SHOW: &str = "b475447846f37cc426add800b995a7859c169c53c72b62de6338c0c40a5dacea";
const EPISODES: &str = "3539d746cf882f3909660de40b4ef472b3f5893a0761d617c282541de5d412c5";
const PAGE: usize = 50;

#[derive(Serialize)]
pub struct Podcast {
    uri: String,
    name: String,
    publisher: String,
    description: String,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Episode {
    uri: String,
    name: String,
    image: Option<String>,
    released: String,
    duration_ms: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodePage {
    episodes: Vec<Episode>,
    total: Option<u64>,
    next_offset: Option<usize>,
}

fn title(data: &Value) -> Option<String> {
    Some(data["name"].as_str()?.trim())
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
}

fn show(data: &Value) -> Option<Podcast> {
    let uri = data["uri"].as_str()?;
    if !catalog_uri(uri, "spotify:show:")
        || data["__typename"]
            .as_str()
            .is_some_and(|kind| kind != "Podcast")
    {
        return None;
    }
    Some(Podcast {
        uri: uri.into(),
        name: title(data)?,
        publisher: data["publisher"]["name"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .into(),
        description: data["description"]
            .as_str()
            .unwrap_or_default()
            .trim()
            .into(),
        image: artwork(&data["coverArt"], 400),
    })
}

fn shows(response: &Value) -> Result<Vec<Podcast>> {
    let items = response["data"]["searchV2"]["podcasts"]["items"]
        .as_array()
        .ok_or_else(|| Error::Other("Spotify couldn’t search podcasts.".into()))?;
    let mut seen = HashSet::new();
    Ok(items
        .iter()
        .filter_map(|row| show(&row["data"]))
        .filter(|p| seen.insert(p.uri.clone()))
        .collect())
}

#[tauri::command]
pub async fn search_podcasts(state: State<'_, AppState>, query: String) -> Result<Vec<Podcast>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(vec![]);
    }
    if query.len() > 200 {
        return Err(Error::InvalidInput("Search query is too long."));
    }
    let result = state
        .pathfinder(
            "searchPodcasts",
            SEARCH,
            json!({
                "searchTerm":query, "offset":0, "limit":20, "numberOfTopResults":5,
                "includeAudiobooks":false, "includePreReleases":false, "includeAuthors":false
            }),
        )
        .await?;
    shows(&result)
}

#[tauri::command]
pub async fn podcast(state: State<'_, AppState>, uri: String) -> Result<Podcast> {
    if !catalog_uri(&uri, "spotify:show:") {
        return Err(Error::InvalidInput("Expected a Spotify podcast."));
    }
    let result = state.pathfinder("queryShowMetadataV2",SHOW, json!({
        "uri":uri, "includeContentCapabilityTrait":false, "includeEpisodeContentRatingsV2":false
    })).await?;
    show(&result["data"]["podcastUnionV2"])
        .filter(|p| p.uri == uri)
        .ok_or_else(|| Error::Other("This podcast is unavailable.".into()))
}

fn episode(row: &Value) -> Option<Episode> {
    let entity = &row["entity"];
    let data = &entity["data"];
    let uri = entity["_uri"].as_str().or_else(|| data["uri"].as_str())?;
    if !catalog_uri(uri, "spotify:episode:") {
        return None;
    }
    Some(Episode {
        uri: uri.into(),
        name: title(data)?,
        image: artwork(&data["coverArt"], 100),
        released: data["releaseDate"]["isoString"]
            .as_str()
            .unwrap_or_default()
            .split('T')
            .next()
            .unwrap_or_default()
            .into(),
        duration_ms: data["duration"]["totalMilliseconds"]
            .as_u64()
            .unwrap_or_default(),
    })
}

fn episode_page(page: &Value, offset: usize) -> Result<EpisodePage> {
    let rows = page["items"]
        .as_array()
        .ok_or_else(|| Error::Other("Spotify couldn’t load the episodes.".into()))?;
    let total = page["totalCount"].as_u64();
    let end = offset + rows.len();
    let more = total.map_or(rows.len() == PAGE, |n| n > end as u64);
    if (more && rows.is_empty())
        || page["pagingInfo"]["offset"]
            .as_u64()
            .is_some_and(|n| n != offset as u64)
    {
        return Err(Error::Other(
            "Spotify returned an incomplete episode list.".into(),
        ));
    }
    let mut seen = HashSet::new();
    let episodes = rows
        .iter()
        .filter_map(episode)
        .filter(|e| seen.insert(e.uri.clone()))
        .collect();
    Ok(EpisodePage {
        episodes,
        total,
        next_offset: more.then_some(end),
    })
}

#[tauri::command]
pub async fn podcast_episodes(
    state: State<'_, AppState>,
    uri: String,
    offset: u32,
) -> Result<EpisodePage> {
    if !catalog_uri(&uri, "spotify:show:") {
        return Err(Error::InvalidInput("Expected a Spotify podcast."));
    }
    let result = state
        .pathfinder(
            "queryPodcastEpisodes",
            EPISODES,
            json!({
                "uri":uri,"offset":offset,"limit":PAGE,"includeEpisodeContentRatingsV2":false
            }),
        )
        .await?;
    let data = &result["data"]["podcastUnionV2"];
    if data["uri"].as_str().is_some_and(|id| id != uri) {
        return Err(Error::Other("Unexpected podcast.".into()));
    }
    episode_page(&data["episodesV2"], offset as usize)
}

// Never pass an arbitrary URL from the webview to the OS.
fn episode_url(uri: &str) -> Result<String> {
    if !catalog_uri(uri, "spotify:episode:") {
        return Err(Error::InvalidInput("Expected a Spotify episode."));
    }
    Ok(format!(
        "https://open.spotify.com/episode/{}",
        uri.trim_start_matches("spotify:episode:")
    ))
}

#[tauri::command]
pub async fn open_episode(uri: String) -> Result<()> {
    let url = episode_url(&uri)?;
    #[cfg(target_os = "macos")]
    let opener = "/usr/bin/open";
    #[cfg(target_os = "windows")]
    let opener = "explorer.exe";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let opener = "xdg-open";
    let status = tauri::async_runtime::spawn_blocking(move || {
        std::process::Command::new(opener).arg(url).status()
    })
    .await;
    if matches!(status, Ok(Ok(s)) if s.success()) {
        Ok(())
    } else {
        Err(Error::Other(
            "Couldn’t open this episode in Spotify.".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_keeps_unique_shows_only() {
        let podcast = json!({"data":{"uri":"spotify:show:abc","__typename":"Podcast","name":"Science","publisher":{"name":"Team"}}});
        let found = shows(&json!({"data":{"searchV2":{"podcasts":{"items":[
            podcast, null, {"data":{"uri":"spotify:show:book","__typename":"Audiobook","name":"Book"}},podcast
        ]}}}})).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].publisher, "Team");
        assert!(shows(&Value::Null).is_err());
    }

    #[test]
    fn pages_advance_by_raw_rows_and_keep_episode_metadata() {
        let episode = json!({"entity":{"_uri":"spotify:episode:x","data":{"name":"Talk","releaseDate":{"isoString":"2026-01-03T00:00:00Z"},"duration":{"totalMilliseconds":67000}}}});
        let page = episode_page(
            &json!({"items":[episode, null, episode],"totalCount":10}),
            5,
        )
        .unwrap();
        assert_eq!(page.episodes.len(), 1);
        assert_eq!(page.next_offset, Some(8));
        let page = serde_json::to_value(page).unwrap();
        assert_eq!(page["episodes"][0]["durationMs"], 67000);
        assert_eq!(page["episodes"][0]["released"], "2026-01-03");
        assert_eq!(page["nextOffset"], 8);
        assert!(episode_page(&json!({"items":[],"totalCount":2}), 0).is_err());
        assert!(
            episode_page(&json!({"items":[],"totalCount":0}), 0)
                .unwrap()
                .next_offset
                .is_none()
        );
    }

    #[test]
    fn can_only_open_spotify_episode_links() {
        for invalid in [
            "https://example.com/",
            "spotify:track:song",
            "spotify:episode:",
            "spotify:episode:a?b",
            "spotify:episode:../path",
        ] {
            assert!(episode_url(invalid).is_err());
        }
        assert_eq!(
            episode_url("spotify:episode:aB3").unwrap(),
            "https://open.spotify.com/episode/aB3"
        );
    }
}
