mod auth;
mod commands;
mod debug;
mod error;
mod models;
mod playlist;
mod state;

use commands::{catalog, library, lyrics, media};

pub fn run() {
    tauri::Builder::default()
        .manage(state::AppState::new())
        .setup(|app| {
            debug::init(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::auth::sign_in,
            commands::auth::spotify_profile,
            commands::auth::open_spotify_account,
            commands::auth::sign_out,
            commands::auth::spotify_identity,
            commands::auth::spotify_playback_update,
            commands::auth::now_playing,
            commands::auth::auth_status,
            media::resolve_media,
            media::fairplay_certificate,
            media::fairplay_license,
            lyrics::get_lyrics,
            catalog::search,
            library::playlist_tracks,
            library::library,
            library::recently_played,
            library::daily_mixes,
        ])
        .run(tauri::generate_context!())
        .expect("unable to start SSC")
}
