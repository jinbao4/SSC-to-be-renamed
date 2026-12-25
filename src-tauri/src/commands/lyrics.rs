use tauri::State;

use crate::{
    error::{Error, Result},
    models::Lyrics,
    state::AppState,
};

/// Lyrics for one song. `None` when there are none.
#[tauri::command]
pub async fn get_lyrics(
    state: State<'_, AppState>,
    title: String,
    artist: String,
    album: String,
    duration_ms: u64,
) -> Result<Option<Lyrics>> {
    // TODO: your code here. `state.http` is a ready HTTP client.
    let _ = (state, title, artist, album, duration_ms);
    Err(Error::NotImplemented("get_lyrics"))
}
