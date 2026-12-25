import type { Track } from "./types";

// Recently played tracks, kept locally in the browser. No token, no server.
const KEY = "ssc:recents";
const MAX = 16;

function load(): Track[] {
	if (typeof localStorage === "undefined") return [];
	try {
		const raw = localStorage.getItem(KEY);
		return raw ? (JSON.parse(raw) as Track[]) : [];
	} catch {
		return [];
	}
}

class Recents {
	items = $state<Track[]>(load());

	add(track: Track) {
		this.items = [track, ...this.items.filter((t) => t.uri !== track.uri)].slice(0, MAX);
		this.#save();
	}

	clear() {
		this.items = [];
		this.#save();
	}

	#save() {
		try {
			localStorage.setItem(KEY, JSON.stringify(this.items));
		} catch {
			// Storage can be unavailable or full; losing history is harmless.
		}
	}
}

export const recents = new Recents();
