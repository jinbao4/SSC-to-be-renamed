# SSC

A Tauri desktop player. Sign in to Spotify's embedded web player; SSC searches tracks, starts playback and shows playback status and lyrics.

## Run

    bun install --frozen-lockfile
    bun run tauri dev

## Spotify login and playback

Choose **Sign in to Spotify** in the sidebar. SSC opens Spotify's own login page in a separate embedded webview. Spotify handles the password and session cookies; SSC observes the web player token in memory for search requests and uses the embedded web player for protected audio playback. The access token is not written to disk. The embedded web player window needs to stay open while playing.

This uses undocumented Spotify web-player endpoints, which may change without notice and may not comply with Spotify's terms. Use at your own risk.

## Remaining endpoints

Lyrics lookup is still unimplemented. Search and basic player controls now use the embedded web player.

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
