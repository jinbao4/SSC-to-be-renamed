<div align="center">

<img width="100%" src="https://capsule-render.vercel.app/api?type=waving&height=190&color=0:0b3d24,100:1ed760&text=Meet%20SSC&fontColor=ffffff&fontSize=58&fontAlignY=36&desc=to%20be%20renamed&descSize=18&descAlignY=58&animation=fadeIn" alt="Meet SSC (to be renamed)">

<img src="https://readme-typing-svg.demolab.com/?font=JetBrains+Mono&size=20&duration=2600&pause=900&color=1ED760&center=true&vCenter=true&width=560&height=40&lines=A+standalone+Spotify+client;Built+with+Rust%2C+Tauri+and+Svelte;Synced+lyrics;100%2B+Spicetify+themes" alt="A standalone Spotify client built with Rust, Tauri and Svelte">

![Status](https://img.shields.io/badge/status-in%20progress-1ed760?style=for-the-badge&labelColor=121212)
![macOS 14+](https://img.shields.io/badge/macOS-14%2B-1ed760?style=for-the-badge&logo=apple&logoColor=white&labelColor=121212)
![Last commit](https://img.shields.io/github/last-commit/jinbao4/SSC-to-be-renamed/macos?style=for-the-badge&color=1ed760&labelColor=121212)
![Stars](https://img.shields.io/github/stars/jinbao4/SSC-to-be-renamed?style=for-the-badge&color=1ed760&labelColor=121212)

<img src="https://skillicons.dev/icons?i=rust,tauri,svelte,ts,tailwind,bun" alt="Rust, Tauri, Svelte, TypeScript, Tailwind CSS and Bun">

</div>

> [!IMPORTANT]
> SSC is unofficial and has no connection to Spotify. It uses the private endpoints behind Spotify's web player. That likely goes against their Terms of Service. It can break at any time and your account could be restricted. Use it at your own risk.

## What works

| | |
| --- | --- |
| 🎧 **Playback** | Plays Spotify songs on macOS |
| 📚 **Your music** | Playlists and Daily Mixes and search |
| 🎤 **Lyrics** | Synced lyrics that you can click to jump around the song |
| 🎨 **Themes** | 100+ Spicetify themes with a starry sky and a spinning record |
| 🌈 **Colours** | A glow that matches the album cover |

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

Spotify limits how often songs can start. Wait for the time SSC shows and try again.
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
