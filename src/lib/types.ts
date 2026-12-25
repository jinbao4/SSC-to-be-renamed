// Data shared with Rust. Keep in step with src-tauri/src/models.rs.
export interface Track {
	uri: string;
	title: string;
	artist: string;
	album: string;
	durationMs: number;
	artwork: string | null;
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

export type PlayerAction =
	| { action: "toggle" | "next" | "previous" }
	| { action: "seek" | "volume"; value: number }
	| { action: "shuffle" | "repeat"; value: boolean };

export interface AppError {
	kind: "not_implemented" | "invalid_input" | "network" | "other";
	message: string;
}
