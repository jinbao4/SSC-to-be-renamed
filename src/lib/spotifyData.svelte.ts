import {
	errorText,
	spotifyProfile,
	dailyMixes as fetchDailyMixes,
	library as fetchLibrary,
	playlistTracks,
	recentlyPlayed as fetchRecentlyPlayed,
} from "./api";
import type { Playlist, Track } from "./types";

class SpotifyData {
	profileChecked = $state(false);
	profile = $state<Awaited<ReturnType<typeof spotifyProfile>> | null>(null);
	library = $state<Playlist[]>([]);
	recentlyPlayed = $state<Track[]>([]);
	dailyMixes = $state<Playlist[]>([]);
	/** Songs for Home, taken in turn from the first two Daily Mixes. */
	songs = $state.raw<Track[]>([]);

	mixesError = $state("");
	libraryError = $state("");
	loading = $state(false);
	#request = 0;
	#songsFrom = "";

	clear() {
		this.#request++;
		this.profile = null;
		this.profileChecked = false;
		this.loading = false;
		this.library = [];
		this.recentlyPlayed = [];
		this.dailyMixes = [];
		this.songs = [];
		this.#songsFrom = "";
		this.mixesError = "";
		this.libraryError = "";
	}

	async refresh() {
		const request = ++this.#request;
		this.profileChecked = false;
		void spotifyProfile().then((profile) => {
			if (request === this.#request) this.profile = profile;
		}).catch(() => {
			// The menu works with the fallback avatar even when the profile is unavailable.
		}).finally(() => {
			if (request === this.#request) this.profileChecked = true;
		});
		this.loading = true;
		this.mixesError = "";
		this.libraryError = "";
		const [mixes, library, recent] = await Promise.allSettled([
			fetchDailyMixes(),
			fetchLibrary(),
			fetchRecentlyPlayed(),
		]);
		// A response from a previous account must never repopulate Home.
		if (request !== this.#request) return;
		this.loading = false;
		if (mixes.status === "fulfilled") this.dailyMixes = mixes.value;
		else this.mixesError = errorText(mixes.reason);
		if (library.status === "fulfilled") this.library = library.value;
		else this.libraryError = errorText(library.reason);
		if (recent.status === "fulfilled") this.recentlyPlayed = recent.value;
		await this.#loadSongs(request);
	}

	async #loadSongs(request: number) {
		const mixes = this.dailyMixes.slice(0, 2);
		const from = mixes.map((mix) => mix.uri).join();
		if (from === this.#songsFrom) return;
		const lists: Track[][] = [];
		for (const mix of mixes) {
			// Home is fine without these, so a mix that doesn't load is just left out.
			const tracks = await playlistTracks(mix.uri).then((found) => found.tracks, () => []);
			if (request !== this.#request) return;
			lists.push(tracks);
		}
		const mixed = Array.from({ length: 12 }, (_, i) => lists.map((tracks) => tracks[i])).flat();
		const seen = new Set<string>();
		this.songs = mixed.filter((track) => track && !seen.has(track.uri) && seen.add(track.uri)).slice(0, 12);
		if (this.songs.length) this.#songsFrom = from;
	}
}

export const spotifyData = new SpotifyData();
