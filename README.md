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
> SSC is unofficial and has no connection to Spotify. It uses the private endpoints behind Spotify's web player, which likely goes against their Terms of Service. It can break at any time, and your account could be restricted. Use it at your own risk.

## What works

| | |
| --- | --- |
| 🎧 **Playback** | Plays Spotify songs on macOS. Starting lots of songs quickly can make Spotify limit you for a while. |
| 📚 **Your music** | Your playlists, Daily Mixes, search and recently played. |
| 🎤 **Lyrics** | Synced lyrics from LRCLIB. Click a line to jump to it. |
| 🎨 **Themes** | 100+ Spicetify themes, plus a starry sky and a spinning record. |
| 🌈 **Colours** | A glow that matches the album cover. |

**On the way:** artist and album pages, a queue, Liked Songs and Windows.

## Run it

You need a Mac with macOS 14 or newer, [Bun](https://bun.sh) and [Rust](https://rustup.rs).

```sh
git clone -b macos https://github.com/jinbao4/SSC-to-be-renamed.git
cd SSC-to-be-renamed
bun install --frozen-lockfile
bun run tauri dev
```

| Branch | What it's for |
| --- | --- |
| `macos` | The Mac app |
| `main` | The Windows version. It's early, and Spotify songs don't play there yet. |

Want to work on it? See [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

Theme colours come from [spicetify-themes](https://github.com/spicetify/spicetify-themes) (MIT), and lyrics from [LRCLIB](https://lrclib.net).
