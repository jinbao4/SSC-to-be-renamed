//! Data shared with the frontend. Keep in step with src/lib/types.ts.
#![allow(dead_code)] // remove once the commands build these

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub artwork: Option<String>,
    #[serde(default)]
    pub explicit: bool,
    /// Who made it, so their names can open their pages.
    #[serde(default)]
    pub artists: Vec<Link>,
    #[serde(default)]
    pub album_uri: Option<String>,
}

/// The name of something that has its own page, such as an artist.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub uri: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub enum AlbumKind {
    Album,
    Single,
    #[serde(rename = "EP")]
    Ep,
    Compilation,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    pub uri: String,
    pub name: String,
    pub kind: AlbumKind,
    pub image: Option<String>,
    /// Empty when unknown
    pub year: String,
    pub artists: Vec<Link>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Artist {
    pub uri: String,
    pub name: String,
    pub image: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistDetail {
    pub artist: Artist,
    pub monthly_listeners: Option<u64>,
    /// Most popular first
    pub popular: Vec<Track>,
    /// Newest first
    pub albums: Vec<Album>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDetail {
    pub album: Album,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub uri: String,
    pub name: String,
    pub description: String,
    pub image: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    pub track: Track,
    pub playing: bool,
    pub position_ms: u64,
    /// 0 to 100
    pub volume: u8,
    pub shuffle: bool,
    pub repeat: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    /// LRC text, `[mm:ss.xx] line`. The frontend parses it.
    pub synced: Option<String>,
    pub plain: Option<String>,
}

/// Sent as `{ action: "seek", value: 1000 }` or `{ action: "next" }`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "action", content = "value", rename_all = "snake_case")]
pub enum PlayerAction {
    Toggle,
    Next,
    Previous,
    /// Milliseconds from the start
    Seek(u64),
    /// 0 to 100
    Volume(u8),
    Shuffle(bool),
    Repeat(bool),
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json};

    #[test]
    fn reads_player_actions() {
        let read = |v| from_value::<PlayerAction>(v).unwrap();
        assert_eq!(read(json!({ "action": "next" })), PlayerAction::Next);
        assert_eq!(
            read(json!({ "action": "seek", "value": 1000 })),
            PlayerAction::Seek(1000)
        );
    }
}
