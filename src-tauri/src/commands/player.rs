//! Hands each command to the Spotify client. The work happens in client.rs.
use tauri::State;

use crate::{
    error::Result,
    models::{NowPlaying, PlayerAction},
    state::AppState,
};

/// What the Spotify app is playing. `None` when it's closed or stopped.
#[tauri::command(async)]
pub fn now_playing(state: State<'_, AppState>) -> Result<Option<NowPlaying>> {
    state.spotify.now_playing()
}

/// Play/pause, skip, seek, volume, shuffle and repeat.
#[tauri::command(async)]
pub fn player_control(state: State<'_, AppState>, action: PlayerAction) -> Result<()> {
    state.spotify.player_control(action)
}

/// Start a track, album or playlist.
#[tauri::command(async)]
pub fn play_uri(state: State<'_, AppState>, uri: String) -> Result<()> {
    state.spotify.play_uri(uri)
}
