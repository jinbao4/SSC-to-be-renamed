import { expect, test } from "bun:test";

test("a playlist's songs show up as one playlist", async () => {
	const previous = globalThis.$state;
	globalThis.$state = (value) => value;
	try {
		const { recents } = await import(`../src/lib/recents.svelte.ts?${Math.random()}`);
		const song = (id) => ({ uri: `spotify:track:${id}`, title: id });
		const mix = { uri: "spotify:playlist:mix", name: "Mix" };
		recents.add(song("a"));
		recents.source = mix;
		recents.add(song("b"));
		recents.add(song("c"));
		expect(recents.entries.map((e) => e.uri)).toEqual([mix.uri, "spotify:track:a"]);
		expect(recents.items.map((t) => t.title)).toEqual(["c", "b", "a"]);
		recents.source = null;
		recents.add(song("a"));
		expect(recents.entries.map((e) => e.uri)).toEqual(["spotify:track:a", mix.uri]);
	} finally {
		globalThis.$state = previous;
	}
});
