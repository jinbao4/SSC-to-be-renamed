# SSC

A Tauri desktop player. Sign in to Spotify's embedded web player; SSC searches tracks, starts playback and shows playback status and lyrics.

## Run

    bun install --frozen-lockfile
    bun run tauri dev

## Spotify login and playback

Choose **Sign in to Spotify** in the sidebar. SSC opens Spotify's login page in an embedded webview. Spotify handles the password and keeps its session cookies in the webview's persistent profile. SSC observes the webview's `/api/token` and client-token responses, validates that they came from `open.spotify.com`, and keeps the short-lived identity in memory for direct Spotify API requests. The bearer token is not written to disk; when it expires, sign in again to let Spotify issue a fresh token from the saved browser session. **Sign out** clears the in-memory identity and navigates the webview to Spotify's logout page.

Playback is being moved away from Spotify's web-player UI to Spotify's encrypted media manifests and its FairPlay license flow. This direct playback path is not yet fully wired into the app's Tauri permissions and should not be considered working.

This uses undocumented Spotify web-player endpoints, which may change without notice and may not comply with Spotify's terms. Use at your own risk.

## Remaining endpoints

Lyrics lookup is still unimplemented.

| Command | File | Returns |
| --- | --- | --- |
| `get_lyrics` | `src-tauri/src/commands/lyrics.rs` | LRC or plain text, or `None` |

## Add another command

1. Write the function in `src-tauri/src/commands/`.
2. Add it to `generate_handler!` in `src-tauri/src/lib.rs`.
3. Add its name to `src-tauri/build.rs`.
4. Add `allow-<name>`, with dashes, to `src-tauri/capabilities/default.json`.
5. Add a wrapper in `src/lib/api.ts`.

Data shapes live in `src-tauri/src/models.rs` and `src/lib/types.ts`. Change both together.

## Check

    bun run check
    bun test
    cd src-tauri && cargo test
