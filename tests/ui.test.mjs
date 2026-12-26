import { expect, test } from "bun:test";

test("the lyrics hide the right-hand panel until they close", async () => {
	globalThis.$state ??= (value) => value;
	const { ui } = await import("../src/lib/ui.svelte.ts");
	ui.nowPlayingOpen = true;
	expect(ui.panel).toBe("playing");
	ui.setLyrics(true);
	expect(ui.panel).toBeNull();
	// It can still be opened over the lyrics, and closing it leaves just the lyrics.
	ui.queueOpen = true;
	expect(ui.panel).toBe("queue");
	ui.queueOpen = false;
	expect(ui.panel).toBeNull();
	ui.toggleNowPlaying();
	expect(ui.panel).toBe("playing");
	ui.toggleNowPlaying();
	expect(ui.panel).toBeNull();
	ui.setLyrics(false);
	expect(ui.panel).toBe("playing");
	// On other pages, closing it still sticks.
	ui.toggleNowPlaying();
	expect(ui.panel).toBeNull();
	ui.setLyrics(true);
	ui.setLyrics(false);
	expect(ui.panel).toBeNull();
});
