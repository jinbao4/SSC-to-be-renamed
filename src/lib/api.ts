// The only file that calls Rust. One function per command.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { isLocal } from "./localFiles.svelte";
import type { Quality } from "./preferences.svelte";
import type { AlbumDetail, AppError, ArtistDetail, EpisodePage, Lyrics, NowPlaying, Playlist, Podcast, Track } from "./types";

export const signIn = () => invoke<void>("sign_in");

export const signOut = () => invoke<void>("sign_out");

export const spotifyProfile = () => invoke<{ name: string; image: string | null; account: string | null }>("spotify_profile");
export const openSpotifyAccount = () => invoke<void>("open_spotify_account");

// Boolean only: whether Marble holds a usable Spotify identity. No token crosses.
export const authStatus = () => invoke<boolean>("auth_status");

export type UnlockUsage = { count: number; hours: number; saved: boolean };
export const unlockUsage = () => invoke<UnlockUsage>("unlock_usage");

export const nowPlaying = () => invoke<NowPlaying | null>("now_playing");

export const resolveMedia = (uri: string, quality: Quality) =>
	invoke<{ playlistUrl: string; fileId: string }>("resolve_media", { uri, quality });

export const fairplayCertificate = () => invoke<number[]>("fairplay_certificate");

export const fairplayLicense = (challenge: Uint8Array) =>
	invoke<number[]>("fairplay_license", { challenge: Array.from(challenge) });

export const getLyrics = ({ uri, title, artist, album, durationMs }: Track) =>
	isLocal(uri) || uri.startsWith("spotify:episode:") ? Promise.resolve(null) : invoke<Lyrics | null>("get_lyrics", { title, artist, album, durationMs });

export const search = (query: string) => invoke<Track[]>("search", { query });

export const playlistTracks = (uri: string) =>
	invoke<{ playlist: Playlist; tracks: Track[] }>("playlist_tracks", { uri });
export const library = () => invoke<Playlist[]>("library");

export const setTrackLiked = (uri: string, liked: boolean) => invoke<void>("set_track_liked", { uri, liked });
export const searchPodcasts = (query: string) => invoke<Podcast[]>("search_podcasts", { query });
export const podcast = (uri: string) => invoke<Podcast>("podcast", { uri });
export const podcastEpisodes = (uri: string, offset: number) => invoke<EpisodePage>("podcast_episodes", { uri, offset });
export const resolveEpisode = ({ uri, album, artist, title }: Track) =>
	invoke<string>("resolve_episode", { uri, show: album, publisher: artist, title });
export const openEpisode = (uri: string) => invoke<void>("open_episode", { uri });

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
		if (estimated) return "Spotify refused to unlock this song (429) and didn’t say how long to wait. Press Play to try again when you’re ready. We recommend waiting a little first.";
		const retry = new Date(Date.now() + seconds * 1000);
		const when = seconds >= 86400 ? retry.toLocaleString() : retry.toLocaleTimeString();
		return `Spotify asked Marble to wait until ${when} before starting another song (429).`;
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
