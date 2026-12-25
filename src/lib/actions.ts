import { player } from "./player.svelte";
import { recents } from "./recents.svelte";
import type { Track } from "./types";

// Play a track and record it in the local recently-played list.
export function playTrack(track: Track) {
	recents.source = null;
	void player.play(track);
}

// Start only on a primary press. Browsing and keyboard focus make no media requests.
export function prepareTrack(track?: Track) {
	return (node: HTMLElement) => {
		if (!track) return;
		const prepare = (event: PointerEvent) => {
			if (event.button === 0 && event.isPrimary) player.prepare(track);
		};
		node.addEventListener("pointerdown", prepare);
		return () => node.removeEventListener("pointerdown", prepare);
	};
}
