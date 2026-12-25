mod client;
mod commands;
mod error;
mod models;
mod state;

use commands::{catalog, lyrics, player};

pub fn run() {
    tauri::Builder::default()
        .manage(state::AppState::new())
        .invoke_handler(tauri::generate_handler![
            player::now_playing,
            player::player_control,
            player::play_uri,
            lyrics::get_lyrics,
            catalog::search,
        ])
        .run(tauri::generate_context!())
        .expect("unable to start SSC")
}
