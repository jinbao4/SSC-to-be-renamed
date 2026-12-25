# SSC

A Tauri desktop player. The Spotify app plays the music. SSC shows what's playing, controls it and adds lyrics.

## Run

    bun install --frozen-lockfile
    bun run tauri dev

## Endpoints to write

Each one returns `NotImplemented` until you fill it in. The interface is already connected to all five.

| Command | File | Returns |
| --- | --- | --- |
| `now_playing` | `src-tauri/src/client.rs` | the current song, or `None` |
| `player_control` | `src-tauri/src/client.rs` | nothing |
| `play_uri` | `src-tauri/src/client.rs` | nothing |
| `get_lyrics` | `src-tauri/src/commands/lyrics.rs` | LRC or plain text, or `None` |
| `search` | `src-tauri/src/commands/catalog.rs` | a list of songs |

Start with `now_playing`: the player bar, home page and lyrics page all depend on it.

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
