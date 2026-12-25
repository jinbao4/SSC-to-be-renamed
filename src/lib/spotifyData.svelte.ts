import {
	errorText,
	spotifyProfile,
	dailyMixes as fetchDailyMixes,
	library as fetchLibrary,
	recentlyPlayed as fetchRecentlyPlayed,
} from "./api";
import type { Playlist, Track } from "./types";

class SpotifyData {
	profile = $state<Awaited<ReturnType<typeof spotifyProfile>> | null>(null);
	library = $state<Playlist[]>([]);
	recentlyPlayed = $state<Track[]>([]);
	dailyMixes = $state<Playlist[]>([]);

	mixesError = $state("");
	libraryError = $state("");
	loading = $state(false);
	#request = 0;

	clear() {
		this.#request++;
		this.profile = null;
		this.loading = false;
		this.library = [];
		this.recentlyPlayed = [];
		this.dailyMixes = [];
		this.mixesError = "";
		this.libraryError = "";
	}

	async refresh() {
		const request = ++this.#request;
		void spotifyProfile().then((profile) => {
			if (request === this.#request) this.profile = profile;
		}).catch(() => {
			// The menu works with the fallback avatar even when the profile is unavailable.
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
	}
}

export const spotifyData = new SpotifyData();
