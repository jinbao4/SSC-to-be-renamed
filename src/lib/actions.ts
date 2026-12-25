import { player } from "./player.svelte";
import type { Track } from "./types";

// Play a track and record it in the local recently-played list.
export function playTrack(track: Track) {
	void player.play(track);
}

// Wait for deliberate hover or keyboard focus. A quick click gets a head start on press.
export function prepareTrack(track?: Track) {
	return (node: HTMLElement) => {
		if (!track) return;
		const controller = new AbortController();
		const options = { signal: controller.signal };
		let timer: ReturnType<typeof setTimeout>;
		function cancel() { clearTimeout(timer); }
		const prepare = () => {
			cancel();
			if (player.now?.track.uri !== track?.uri) player.prepare(track);
		};
		function schedule() {
			cancel();
			timer = setTimeout(prepare, 90);
		}
		node.addEventListener("pointerenter", schedule, options);
		node.addEventListener("focus", schedule, options);
		node.addEventListener("pointerdown", prepare, options);
		node.addEventListener("pointerleave", cancel, options);
		node.addEventListener("blur", cancel, options);
		return () => {
			cancel();
			controller.abort();
		};
	};
}
