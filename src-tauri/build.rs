fn main() {
    // Every command is listed here, in lib.rs, and as `allow-<name>` in
    // capabilities/default.json. Miss one and the call is rejected.
    let commands = &[
        "now_playing",
        "player_control",
        "play_uri",
        "get_lyrics",
        "search",
    ];
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(commands)),
    )
    .expect("tauri build script failed");
}
