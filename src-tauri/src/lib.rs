mod auth;
mod commands;
mod debug;
mod error;
mod models;
mod playback_limit;
mod playlist;
mod podcast_audio;
mod session;
mod state;
mod unlocks;

use commands::{catalog, library, lyrics, media};
use tauri::Manager;

#[tauri::command]
fn login_start() -> bool {
    std::env::args_os().any(|arg| arg == "--login")
}

pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--login")
                .build(),
        )
        .setup(|app| {
            debug::init(app.handle());
            let cooldown = app.path().app_cache_dir().ok().and_then(|dir| {
                std::fs::create_dir_all(&dir).ok()?;
                Some(dir.join("playback-limit.json"))
            });
            let network = app.path().app_config_dir().ok().and_then(|dir| {
                std::fs::create_dir_all(&dir).ok()?;
                Some(dir.join("network.json"))
            });
            let state = state::AppState::new(cooldown, network);
            state.playback_limit.event(playback_limit::Event::Started);
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            login_start,
            commands::settings::proxy_settings,
            commands::settings::open_spotify_settings,
            commands::auth::sign_in,
            commands::auth::spotify_profile,
            commands::auth::open_spotify_account,
            commands::auth::sign_out,
            commands::auth::spotify_identity,
            commands::auth::spotify_playback_update,
            commands::auth::now_playing,
            commands::auth::auth_status,
            unlocks::unlock_usage,
            media::resolve_media,
            media::fairplay_certificate,
            media::fairplay_license,
            lyrics::get_lyrics,
            catalog::search,
            commands::artists::artist,
            commands::artists::album,
            library::playlist_tracks,
            commands::liked::set_track_liked,
            commands::podcasts::search_podcasts,
            commands::podcasts::podcast,
            commands::podcasts::podcast_episodes,
            commands::podcasts::open_episode,
            podcast_audio::resolve_episode,
            library::library,
            library::recently_played,
            library::daily_mixes,
        ])
        .run(tauri::generate_context!())
        .expect("unable to start Marble")
}
