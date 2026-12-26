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
