// The only file that calls Rust. One function per command.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { isLocal } from "./localFiles.svelte";
import type { Quality } from "./preferences.svelte";
import type { AlbumDetail, AppError, ArtistDetail, Lyrics, NowPlaying, Playlist, Track } from "./types";

export const signIn = () => invoke<void>("sign_in");

export const signOut = () => invoke<void>("sign_out");

export const spotifyProfile = () => invoke<{ name: string; image: string | null; account: string | null }>("spotify_profile");
export const openSpotifyAccount = () => invoke<void>("open_spotify_account");

// Boolean only: whether SSC holds a usable Spotify identity. No token crosses.
export const authStatus = () => invoke<boolean>("auth_status");

export const nowPlaying = () => invoke<NowPlaying | null>("now_playing");
export const setSpotifyPlaybackCapture = async (enabled: boolean) => {
	if (desktop()) await invoke<void>("set_spotify_playback_capture", { enabled });
};

export const resolveMedia = (uri: string, quality: Quality) =>
	invoke<{ playlistUrl: string; fileId: string }>("resolve_media", { uri, quality });

export const fairplayCertificate = () => invoke<number[]>("fairplay_certificate");

export const fairplayLicense = (challenge: Uint8Array) =>
	invoke<number[]>("fairplay_license", { challenge: Array.from(challenge) });

export const getLyrics = ({ uri, title, artist, album, durationMs }: Track) =>
	isLocal(uri) ? Promise.resolve(null) : invoke<Lyrics | null>("get_lyrics", { title, artist, album, durationMs });

export const search = (query: string) => invoke<Track[]>("search", { query });

export const playlistTracks = (uri: string) =>
	invoke<{ playlist: Playlist; tracks: Track[] }>("playlist_tracks", { uri });
export const library = () => invoke<Playlist[]>("library");

export const recentlyPlayed = () => invoke<Track[]>("recently_played");

export const artist = (uri: string) => invoke<ArtistDetail>("artist", { uri });

export const album = (uri: string) => invoke<AlbumDetail>("album", { uri });

export const dailyMixes = () => invoke<Playlist[]>("daily_mixes");

export function toAppError(e: unknown): AppError {
	if (typeof e === "object" && e !== null && "kind" in e && "message" in e) return e as AppError;
	return { kind: "other", message: e instanceof Error ? e.message : String(e) };
}

export function errorText(e: unknown): string {
	const { kind, message } = toAppError(e);
	if (kind === "playback_limited") {
		const { seconds, estimated } = message;
		const retry = new Date(Date.now() + seconds * 1000);
		if (estimated) {
			const about = seconds < 90 ? `${Math.round(seconds)} seconds` : `${Math.round(seconds / 60)} minutes`;
			return `Spotify refused this song (429) without saying why. It's best to wait about ${about}, but you can press Play to try now.`;
		}
		const when = seconds >= 86400 ? retry.toLocaleString() : retry.toLocaleTimeString();
		return `Spotify asked SSC to wait until ${when} before starting another song (429).`;
	}
	return kind === "not_implemented" ? `${message} isn't written yet` : message;
}

export const desktop = () => typeof window !== "undefined" && isTauri();
export const loginStart = () => invoke<boolean>("login_start");
export const startupEnabled = () => invoke<boolean>("plugin:autostart|is_enabled");
export const changeStartup = (enable: boolean) =>
	invoke<void>(enable ? "plugin:autostart|enable" : "plugin:autostart|disable");

export const openSpotifySettings = () => invoke<void>("open_spotify_settings");
export type ProxyConfig = { kind: "System" | "No proxy" | "HTTP" | "SOCKS4" | "SOCKS5"; address: string };
export const proxySettings = (config?: ProxyConfig) => invoke<ProxyConfig>("proxy_settings", { config });
