fn main() {
    // Every command is listed here, in lib.rs, and as `allow-<name>` in
    // capabilities/default.json. Miss one and the call is rejected.
    let commands = &[
        "login_start",
        "proxy_settings",
        "open_spotify_settings",
        "sign_in",
        "spotify_profile",
        "open_spotify_account",
        "sign_out",
        "spotify_identity",
        "spotify_playback_update",
        "now_playing",
        "auth_status",
        "unlock_usage",
        "resolve_media",
        "fairplay_certificate",
        "fairplay_license",
        "get_lyrics",
        "search",
        "artist",
        "album",
        "playlist_tracks",
        "set_track_liked",
        "search_podcasts",
        "podcast",
        "podcast_episodes",
        "open_episode",
        "resolve_episode",
        "library",
        "recently_played",
        "daily_mixes",
    ];
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("tauri build script failed");
}
