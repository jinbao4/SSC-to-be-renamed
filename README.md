<div align="center">

<img width="100%" src="https://capsule-render.vercel.app/api?type=waving&height=150&color=0:0b3d24,100:1ed760&text=Meet%20SSC&fontColor=ffffff&fontSize=48&fontAlignY=36&desc=to%20be%20renamed&descSize=18&descAlignY=58" alt="Meet SSC (to be renamed)">

A standalone Spotify client built with Rust and Tauri and Svelte.

![Status](https://img.shields.io/badge/status-in%20progress-1ed760?style=flat-square&labelColor=121212)
![macOS 14+](https://img.shields.io/badge/macOS-14%2B-1ed760?style=flat-square&logo=apple&logoColor=white&labelColor=121212)
![Last commit](https://img.shields.io/github/last-commit/jinbao4/SSC-to-be-renamed/macos?style=flat-square&color=1ed760&labelColor=121212)

</div>

> [!IMPORTANT]
> SSC is unofficial and has no connection to Spotify. It uses the private endpoints behind Spotify's web player. That likely goes against their Terms of Service. It can break at any time and your account could be restricted. Use it at your own risk.

## What works

- Plays Spotify songs on macOS
- Playlists and Daily Mixes and search
- Synced lyrics that you can click to jump around the song
- 100+ Spicetify themes
- A glow that matches the album cover

## Hopes and dreams

- [ ] A real name
- [ ] Artist and album pages
- [ ] A queue
- [ ] Liked Songs
- [ ] Podcasts
- [ ] Picking which device plays
- [ ] A Windows version that plays music
- [ ] A download so you don't have to build it yourself

## Run it

You need a Mac with macOS 14 or newer. You also need [Bun](https://bun.sh) and [Rust](https://rustup.rs).

```sh
git clone -b macos https://github.com/jinbao4/SSC-to-be-renamed.git
cd SSC-to-be-renamed
bun install --frozen-lockfile
bun run tauri dev
```

| Branch | What it's for |
| --- | --- |
| `macos` | The Mac app |
| `main` | The Windows version. It's early and Spotify songs don't play there yet. |

## Made with AI

Some parts of SSC are made with AI. That includes some of the code and the design and this README.

We fully accept that and we're not hiding it. The ideas and the decisions are ours. AI helps us build them faster.

It also gets things wrong sometimes. If something looks off then open an issue. Pull requests made with AI are welcome too. Just test them first.

## Q&A

<details>
<summary>Do I need Spotify Premium?</summary>

No. SSC is being built and tested on a free account.
</details>

<details>
<summary>Can my account get banned?</summary>

It could be restricted. Spotify doesn't allow unofficial clients.
</details>

<details>
<summary>Does SSC see my password?</summary>

No. You sign in on Spotify's own page inside the app.
</details>

<details>
<summary>Why did my song stop with a 429?</summary>

Spotify limits how often songs can start. SSC suggests a wait, but you can press Play to try sooner.
</details>

<details>
<summary>Why did SSC ask me to sign in again?</summary>

Spotify ends a sign-in after a while. SSC opens Spotify's sign-in page once to continue, and your queue stays where it was.
</details>

<details>
<summary>Is it a Spicetify theme?</summary>

No. It's a separate app that borrows Spicetify's theme colours.
</details>

<details>
<summary>Why is it called SSC?</summary>

It's a placeholder until it gets a real name.
</details>

## Helping out

See [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

- Theme colours from [spicetify-themes](https://github.com/spicetify/spicetify-themes) (MIT)
- Lyrics from [LRCLIB](https://lrclib.net)
