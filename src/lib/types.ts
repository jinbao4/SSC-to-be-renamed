// Data shared with Rust. Keep in step with src-tauri/src/models.rs.
export interface Track {
	uri: string;
	title: string;
	artist: string;
	album: string;
	durationMs: number;
	artwork: string | null;
	explicit?: boolean;
	/** Who made it, so their names can open their pages. */
	artists?: Link[];
	albumUri?: string | null;
}

/** The name of something that has its own page. */
export interface Link {
	uri: string;
	name: string;
}

export interface Album extends Link {
	kind: "Album" | "Single" | "EP" | "Compilation";
	image: string | null;
	year: string;
	artists: Link[];
}

export interface ArtistDetail {
	artist: Link & { image: string | null };
	monthlyListeners: number | null;
	/** Most popular first. */
	popular: Track[];
	/** Newest first. */
	albums: Album[];
}

export interface AlbumDetail {
	album: Album;
	tracks: Track[];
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
	kind: "not_implemented" | "session_ended" | "invalid_input" | "track_unavailable" | "network" | "other";
	message: string;
} | { kind: "playback_limited"; message: { seconds: number; estimated: boolean } };

export interface Podcast extends Link {
	publisher: string;
	description: string;
	image: string | null;
}

export interface Episode extends Link {
	image: string | null;
	durationMs: number;
	released: string;
}

export interface EpisodePage {
	episodes: Episode[];
	total: number | null;
	nextOffset: number | null;
}
