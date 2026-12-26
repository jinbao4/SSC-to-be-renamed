# Working on Marble

The app's screens are Svelte, in `src/`. Everything that talks to Spotify is Rust, in `src-tauri/src/`.

Parts that still need writing are marked `TODO: your code here`:

    grep -rn "TODO: your code here" src-tauri/src

## Add a command

1. Write the function in `src-tauri/src/commands/`.
2. Add it to `generate_handler!` in `src-tauri/src/lib.rs`.
3. Add its name to `src-tauri/build.rs`.
4. Add `allow-<name>`, with dashes, to `src-tauri/capabilities/default.json`.
5. Add a wrapper in `src/lib/api.ts`.

Data shapes live in `src-tauri/src/models.rs` and `src/lib/types.ts`. Change both together.

## Check your work

    bun run check
    bun test
    cd src-tauri && cargo test

`cargo test` needs the `build` folder, so run `bun run build` once first.

## Commits

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org), such as `feat: add a queue`.
