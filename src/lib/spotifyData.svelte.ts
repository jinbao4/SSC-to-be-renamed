import {
	errorText,
	spotifyProfile,
	dailyMixes as fetchDailyMixes,
	library as fetchLibrary,
	playlistTracks,
	recentlyPlayed as fetchRecentlyPlayed,
} from "./api";
import { likedSongs } from "./likedSongs.svelte";
import { playlistCache } from "./playlistCache";
import type { Playlist, Track } from "./types";

// The last library and mixes, so Home is there as soon as Marble opens. They're replaced as
// soon as Spotify answers, and dropped if someone else has signed in.
const SAVED = "ssc:home";
type Home = { account: string; library: Playlist[]; dailyMixes: Playlist[] };

function savedHome(): Home | null {
	try {
		const home = JSON.parse(localStorage.getItem(SAVED) ?? "null");
		return typeof home?.account === "string" && Array.isArray(home.library) && Array.isArray(home.dailyMixes) ? home : null;
	} catch {
		return null;
	}
}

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

	/** Forgets the saved Home. For signing out. */
	forget() {
		try { localStorage.removeItem(SAVED); } catch { /* Nothing was saved. */ }
	}

	clear() {
		playlistCache.clear();
		likedSongs.clear();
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
		const saved = this.library.length || this.dailyMixes.length ? null : savedHome();
		const arrived = { mixes: false, library: false };
		if (saved) {
			this.library = saved.library;
			this.dailyMixes = saved.dailyMixes;
		}
		void spotifyProfile().then((profile) => {
			if (request !== this.#request) return;
			this.profile = profile;
			if (saved && profile.account !== saved.account) {
				if (!arrived.library) this.library = [];
				if (!arrived.mixes) this.dailyMixes = [];
			}
			this.#remember(arrived);
		}).catch(() => {
			// The menu works with the fallback avatar even when the profile is unavailable.
		}).finally(() => {
			if (request === this.#request) this.profileChecked = true;
		});
		this.loading = true;
		this.mixesError = "";
		this.libraryError = "";
		// Each part shows as soon as it arrives.
		// A response from a previous account must never repopulate Home.
		const show = async <T>(from: Promise<T>, done: (value: T) => unknown, failed?: (message: string) => void) => {
			try {
				const value = await from;
				if (request === this.#request) await done(value);
			} catch (error) {
				if (request === this.#request) failed?.(errorText(error));
			}
		};
		await Promise.all([
			show(fetchDailyMixes(), (mixes) => {
				this.dailyMixes = mixes;
				arrived.mixes = true;
				return this.#loadSongs(request);
			}, (message) => (this.mixesError = message)),
			show(fetchLibrary(), (library) => {
				this.library = library;
				arrived.library = true;
			}, (message) => (this.libraryError = message)),
			show(fetchRecentlyPlayed(), (recent) => (this.recentlyPlayed = recent)),
		]);
		if (request !== this.#request) return;
		this.loading = false;
		this.#remember(arrived);
	}

	#remember(arrived: { mixes: boolean; library: boolean }) {
		const account = this.profile?.account;
		if (!account || !arrived.mixes || !arrived.library) return;
		try {
			localStorage.setItem(SAVED, JSON.stringify({ account, library: this.library, dailyMixes: this.dailyMixes } satisfies Home));
		} catch { /* Home still loads from Spotify. */ }
	}

	async #loadSongs(request: number) {
		const mixes = this.dailyMixes.slice(0, 2);
		const from = mixes.map((mix) => mix.uri).join();
		if (from === this.#songsFrom) return;
		// Home is fine without these, so a mix that doesn't load is just left out.
		const lists = await Promise.all(mixes.map((mix) => playlistTracks(mix.uri).then((found) => {
			if (request === this.#request) playlistCache.set(mix.uri, found);
			return found.tracks;
		}, () => [] as Track[])));
		if (request !== this.#request) return;
		const mixed = Array.from({ length: 12 }, (_, i) => lists.map((tracks) => tracks[i])).flat();
		const seen = new Set<string>();
		this.songs = mixed.filter((track) => track && !seen.has(track.uri) && seen.add(track.uri)).slice(0, 12);
		if (this.songs.length) this.#songsFrom = from;
	}
}

export const spotifyData = new SpotifyData();
