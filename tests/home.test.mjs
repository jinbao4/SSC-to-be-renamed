import { beforeEach, expect, test } from "bun:test";

globalThis.$state ??= (value) => value;
globalThis.$state.raw ??= (value) => value;

const mix = (name) => ({ uri: `spotify:playlist:${name}`, name, image: null, description: "" });
let answers;
const store = new Map();

// Other test files swap these too, so they're put back before each test.
beforeEach(() => {
	store.clear();
	globalThis.window ??= globalThis;
	Object.defineProperty(globalThis, "localStorage", {
		configurable: true,
		value: {
			getItem: (key) => store.get(key) ?? null,
			setItem: (key, value) => void store.set(key, value),
			removeItem: (key) => void store.delete(key),
		},
	});
	answers = {
		spotify_profile: async () => ({ name: "Me", image: null, account: "me" }),
		library: async () => [mix("new")],
		daily_mixes: async () => [mix("mix")],
		recently_played: async () => [],
		playlist_tracks: async ({ uri }) => ({ playlist: mix("mix"), tracks: [{ uri: `song-${uri}` }] }),
	};
	window.__TAURI_INTERNALS__ = { invoke: (command, args) => answers[command](args) };
});

async function fresh() {
	const { spotifyData } = await import("../src/lib/spotifyData.svelte.ts");
	spotifyData.clear();
	return spotifyData;
}

test("Home shows what was saved at once, then what Spotify says", async () => {
	const data = await fresh();
	await data.refresh();
	expect(data.songs).toHaveLength(1);
	data.clear();
	expect(data.library).toEqual([]);
	let answer;
	answers.library = () => new Promise((done) => (answer = done));
	const done = data.refresh();
	expect(data.library[0].name).toBe("new");
	await Bun.sleep(0);
	answer([mix("newer")]);
	await done;
	expect(data.library[0].name).toBe("newer");
	expect(JSON.parse(store.get("ssc:home")).library[0].name).toBe("newer");
	data.clear();
	data.forget();
	expect(store.has("ssc:home")).toBe(false);
});

test("another account never sees the saved Home", async () => {
	const data = await fresh();
	store.set("ssc:home", JSON.stringify({ account: "someone", library: [mix("theirs")], dailyMixes: [mix("theirs")] }));
	answers.library = answers.daily_mixes = () => new Promise(() => {});
	void data.refresh();
	await Bun.sleep(5);
	expect(data.library).toEqual([]);
	expect(data.dailyMixes).toEqual([]);
	data.clear();
});

test("one slow or broken part doesn't hold up the rest", async () => {
	const data = await fresh();
	answers.daily_mixes = () => new Promise(() => {});
	answers.recently_played = async () => { throw { kind: "network", message: "no" }; };
	void data.refresh();
	await Bun.sleep(5);
	expect(data.library[0].name).toBe("new");
	expect(data.loading).toBe(true);
	// Nothing half-loaded is saved.
	expect(store.has("ssc:home")).toBe(false);
	data.clear();
});

test("only the last few playlists are kept", async () => {
	const { playlistCache } = await import("../src/lib/playlistCache.ts");
	playlistCache.clear();
	for (let i = 0; i < 12; i++) playlistCache.set(`p${i}`, { playlist: mix("p"), tracks: [] });
	expect(playlistCache.get("p1")).toBeUndefined();
	expect(playlistCache.get("p11")).toBeDefined();
	playlistCache.clear();
	expect(playlistCache.get("p11")).toBeUndefined();
});

test("Liked Songs loads on open, updates only after confirmation, and clears on sign-out", async () => {
	const data = await fresh();
	const { likedSongs } = await import("../src/lib/likedSongs.svelte.ts");
	const uri = "spotify:collection:tracks";
	const old = { uri: "spotify:track:old" }, added = { uri: "spotify:track:new" };
	let reads = 0;
	answers.playlist_tracks = async (args) => {
		expect(args.uri).toBe(uri);
		reads++;
		return { playlist: { uri, name: "Liked Songs" }, tracks: [old] };
	};
	answers.daily_mixes = async () => [];
	await data.refresh();
	expect(reads).toBe(0);
	await likedSongs.refresh();
	expect(reads).toBe(1);
	expect(likedSongs.has(old.uri)).toBe(true);
	let finish;
	answers.set_track_liked = (args) => {
		expect(args).toEqual({ uri: added.uri, liked: true });
		return new Promise((done) => { finish = done; });
	};
	const saving = likedSongs.change(added, true);
	expect(await likedSongs.change(added, true)).toBe(false);
	expect(likedSongs.has(added.uri)).toBe(false);
	finish();
	expect(await saving).toBe(true);
	expect(likedSongs.detail.tracks).toEqual([added, old]);
	answers.set_track_liked = async () => { throw new Error("offline"); };
	await expect(likedSongs.change(old, false)).rejects.toThrow("offline");
	expect(likedSongs.has(old.uri)).toBe(true);
	expect(likedSongs.pending(old.uri)).toBe(false);
	answers.set_track_liked = async (args) => expect(args).toEqual({ uri: old.uri, liked: false });
	await likedSongs.change(old, false);
	expect(likedSongs.detail.tracks).toEqual([added]);
	expect(await likedSongs.change({ uri: "spotify:episode:x" }, true)).toBe(false);
	data.clear();
	expect(likedSongs.detail).toBeNull();
	expect(likedSongs.has(added.uri)).toBe(false);
});

test("late Liked Songs responses cannot undo edits or repopulate a different account", async () => {
	const data = await fresh();
	const { likedSongs } = await import("../src/lib/likedSongs.svelte.ts");
	let respond;
	answers.playlist_tracks = () => new Promise((done) => { respond = done; });
	answers.set_track_liked = async () => {};
	const song = { uri: "spotify:track:abc" };
	const first = likedSongs.refresh();
	await likedSongs.change(song, true);
	respond({ tracks: [] });
	await first;
	expect(likedSongs.detail.tracks).toEqual([song]);
	const second = likedSongs.refresh();
	data.clear();
	respond({ tracks: [song] });
	await second;
	expect(likedSongs.detail).toBeNull();
});
