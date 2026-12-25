import { player } from "./player.svelte";
import type { Track } from "./types";

/** The songs on a page, played in order from that page. */
export class TrackSet {
	#source: () => { uri: string; tracks: Track[] };

	constructor(source: () => { uri: string; tracks: Track[] }) {
		this.#source = source;
	}

	get tracks() {
		return this.#source().tracks;
	}
	/** Whether the player is on this page's songs. */
	get current() {
		return player.playlistUri === this.#source().uri;
	}
	get playing() {
		return this.current && !!(player.now?.playing || player.buffering);
	}
	/** The row of the song that is playing or paused, or -1. */
	get selected() {
		return this.current && this.tracks[player.index]?.uri === player.now?.track.uri ? player.index : -1;
	}

	/** Plays from a row, or from the start. On the current song, plays or pauses it. */
	select(index?: number) {
		if (this.current && (index === undefined || index === this.selected)) {
			player.send({ action: "toggle" });
		} else {
			void player.playList(this.#source().uri, this.tracks, index);
		}
	}
}
