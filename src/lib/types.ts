// Data shared with Rust. Keep in step with src-tauri/src/models.rs.
export interface Track {
	uri: string;
	title: string;
	artist: string;
	album: string;
	durationMs: number;
	artwork: string | null;
	explicit?: boolean;
}

export interface Playlist {
	uri: string;
	name: string;
	description: string;
	image: string | null;
}

export interface NowPlaying {
	track: Track;
	playing: boolean;
	positionMs: number;
	volume: number;
	shuffle: boolean;
	repeat: boolean;
}

export interface Lyrics {
	synced: string | null;
	plain: string | null;
}

export type AppError = {
	kind: "not_implemented" | "invalid_input" | "track_unavailable" | "network" | "other";
	message: string;
} | { kind: "playback_limited"; message: number };
