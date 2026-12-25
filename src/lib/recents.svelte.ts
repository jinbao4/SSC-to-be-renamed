import type { Playlist, Track } from "./types";

// Recently played songs and playlists, kept locally in the browser. No token, no server.
const KEY = "ssc:recents";
const ENTRIES = "ssc:recent-entries";
const MAX = 16;

function load<T>(key: string): T[] | null {
	if (typeof localStorage === "undefined") return null;
	try {
		const saved = JSON.parse(localStorage.getItem(key) ?? "null");
		return Array.isArray(saved) ? saved : null;
	} catch {
		return null;
	}
}

class Recents {
	/** Every song, newest first. */
	items = $state<Track[]>(load<Track>(KEY) ?? []);
	/** The same, but songs played from a playlist are shown as that playlist. */
	entries = $state<(Track | Playlist)[]>(load<Track | Playlist>(ENTRIES) ?? this.items);
	/** The playlist that songs are being played from, if any. */
	source: Playlist | null = null;

	add(track: Track) {
		this.items = [track, ...this.items.filter((t) => t.uri !== track.uri)].slice(0, MAX);
		const entry = this.source ?? track;
		this.entries = [entry, ...this.entries.filter((e) => e.uri !== entry.uri)].slice(0, MAX);
		this.#save();
	}

	clear() {
		this.items = [];
		this.entries = [];
		this.#save();
	}

	#save() {
		try {
			localStorage.setItem(KEY, JSON.stringify(this.items));
			localStorage.setItem(ENTRIES, JSON.stringify(this.entries));
		} catch {
			// Storage can be unavailable or full; losing history is harmless.
		}
	}
}

export const recents = new Recents();
