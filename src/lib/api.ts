// The only file that calls Rust. One function per command.
import { invoke } from "@tauri-apps/api/core";
import type { AppError, Lyrics, NowPlaying, PlayerAction, Track } from "./types";

export const nowPlaying = () => invoke<NowPlaying | null>("now_playing");

export const signIn = () => invoke<void>("sign_in");

export const signOut = () => invoke<void>("sign_out");

export const playerControl = (action: PlayerAction) => invoke<void>("player_control", { action });

export const playUri = (uri: string) => invoke<void>("play_uri", { uri });

export const getLyrics = ({ title, artist, album, durationMs }: Track) =>
	invoke<Lyrics | null>("get_lyrics", { title, artist, album, durationMs });

export const search = (query: string) => invoke<Track[]>("search", { query });

export function toAppError(e: unknown): AppError {
	if (typeof e === "object" && e !== null && "kind" in e && "message" in e) return e as AppError;
	return { kind: "other", message: e instanceof Error ? e.message : String(e) };
}

export function errorText(e: unknown): string {
	const { kind, message } = toAppError(e);
	return kind === "not_implemented" ? `${message} isn't written yet` : message;
}
