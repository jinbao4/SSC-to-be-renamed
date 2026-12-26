import type { Playlist, Track } from "./types";

type Loaded = { playlist: Playlist; tracks: Track[] };

const KEEP = 10;
const loaded = new Map<string, Loaded>();

/** The last few playlists, so going back to one shows it at once while it refreshes. */
export const playlistCache = {
	get(uri: string) {
		return loaded.get(uri);
	},
	set(uri: string, value: Loaded) {
		loaded.delete(uri);
		loaded.set(uri, value);
		if (loaded.size > KEEP) loaded.delete(loaded.keys().next().value!);
	},
	clear() {
		loaded.clear();
	},
};
