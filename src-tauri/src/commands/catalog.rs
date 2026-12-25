use tauri::State;

use crate::{
    error::{Error, Result},
    models::Track,
    state::AppState,
};

/// Songs matching `query`.
#[tauri::command]
pub async fn search(state: State<'_, AppState>, query: String) -> Result<Vec<Track>> {
    // TODO: your code here. `state.http` is a ready HTTP client.
    let _ = (state, query);
    Err(Error::NotImplemented("search"))
}
