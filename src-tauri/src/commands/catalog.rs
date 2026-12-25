use tauri::State;

use crate::{
    error::{Error, Result},
    models::Track,
    state::AppState,
};

/// Songs matching `query`.
#[tauri::command]
pub async fn search(state: State<'_, AppState>, query: String) -> Result<Vec<Track>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    if query.len() > 200 {
        return Err(Error::InvalidInput("search query is too long"));
    }
    state.search_tracks(query).await
}
