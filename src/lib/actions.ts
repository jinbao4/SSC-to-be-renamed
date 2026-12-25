import { player } from "./player.svelte";
import type { Track } from "./types";

// Play a track and record it in the local recently-played list.
export function playTrack(track: Track) {
	void player.play(track);
}

// Look a song up when the mouse rests on it, or on a primary press, so it starts
// sooner. Moving across a list and keyboard focus make no media requests.
const REST_MS = 150;

export function prepareTrack(track?: Track) {
	return (node: HTMLElement) => {
		if (!track) return;
		let resting: ReturnType<typeof setTimeout> | undefined;
		const leave = () => clearTimeout(resting);
		const enter = (event: PointerEvent) => {
			leave();
			if (event.pointerType === "mouse") resting = setTimeout(() => player.prepare(track), REST_MS);
		};
		const press = (event: PointerEvent) => {
			leave();
			if (event.button === 0 && event.isPrimary) player.prepare(track);
		};
		node.addEventListener("pointerenter", enter);
		node.addEventListener("pointerleave", leave);
		node.addEventListener("pointerdown", press);
		return () => {
			leave();
			node.removeEventListener("pointerenter", enter);
			node.removeEventListener("pointerleave", leave);
			node.removeEventListener("pointerdown", press);
		};
	};
}
