//! Artist and album pages.
use tauri::State;

use crate::{
    error::{Error, Result},
    models::{AlbumDetail, ArtistDetail},
    state::AppState,
};

/// An artist, their most popular tracks, and their albums, singles and EPs.
#[tauri::command]
pub async fn artist(state: State<'_, AppState>, uri: String) -> Result<ArtistDetail> {
    // TODO: your code here. Fetch the artist and map it to an `ArtistDetail`.
    let _ = (state, uri);
    Err(Error::NotImplemented("artist"))
}

/// An album and its tracks, in order.
#[tauri::command]
pub async fn album(state: State<'_, AppState>, uri: String) -> Result<AlbumDetail> {
    // TODO: your code here. Fetch the album and map it to an `AlbumDetail`.
    let _ = (state, uri);
    Err(Error::NotImplemented("album"))
}
