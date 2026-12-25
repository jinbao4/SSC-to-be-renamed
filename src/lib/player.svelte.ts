import { errorText, nowPlaying, playUri, playerControl, toAppError } from "./api";
import type { NowPlaying, PlayerAction } from "./types";

const POLL_MS = 1000;
const TICK_MS = 200;

class Player {
	now = $state<NowPlaying | null>(null);
	error = $state<string | null>(null);
	/** Moves smoothly between polls. */
	positionMs = $state(0);

	#syncedAt = 0;
	#stopped = true;
	#poll: ReturnType<typeof setTimeout> | undefined;
	#tick: ReturnType<typeof setInterval> | undefined;

	start() {
		this.#stopped = false;
		this.#loop();
		this.#tick = setInterval(() => this.#advance(), TICK_MS);
		return () => {
			this.#stopped = true;
			clearTimeout(this.#poll);
			clearInterval(this.#tick);
		};
	}

	send(action: PlayerAction) {
		return this.#run(() => playerControl(action));
	}

	play(uri: string) {
		return this.#run(() => playUri(uri));
	}

	async #run(call: () => Promise<void>) {
		try {
			await call();
			await this.#refresh();
		} catch (e) {
			this.error = errorText(e);
		}
	}

	async #loop() {
		let keepGoing = true;
		try {
			await this.#refresh();
		} catch (e) {
			this.error = errorText(e);
			// No point asking again until now_playing is written.
			keepGoing = toAppError(e).kind !== "not_implemented";
		}
		if (keepGoing && !this.#stopped) this.#poll = setTimeout(() => this.#loop(), POLL_MS);
	}

	async #refresh() {
		this.now = await nowPlaying();
		this.#syncedAt = performance.now();
		this.error = null;
		this.#advance();
	}

	#advance() {
		if (!this.now) {
			this.positionMs = 0;
			return;
		}
		const elapsed = this.now.playing ? performance.now() - this.#syncedAt : 0;
		this.positionMs = Math.min(this.now.positionMs + elapsed, this.now.track.durationMs);
	}
}

export const player = new Player();
