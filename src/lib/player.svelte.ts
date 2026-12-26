import {
	authStatus,
	errorText,
	fairplayCertificate,
	fairplayLicense,
	nowPlaying,
	resolveMedia,
	search,
	toAppError,
} from "./api";
import { isLocal } from "./localFiles.svelte";
import { LocalAudio } from "./localAudio";
import { preferences, type Quality } from "./preferences.svelte";
import { recents } from "./recents.svelte";
import type { NowPlaying, Track } from "./types";

interface WebKitMediaSession extends EventTarget {
	update(data: Uint8Array): void;
	close(): void;
}

interface WebKitMediaKeys {
	createSession(type: string, data: Uint8Array): WebKitMediaSession;
}

interface WebKitMediaKeysConstructor {
	new (keySystem: string): WebKitMediaKeys;
}

interface WebKitNeedKeyEvent extends Event {
	initData: ArrayBuffer;
}

interface WebKitKeyMessageEvent extends Event {
	message: ArrayBuffer;
}

interface WebKitAudio extends HTMLAudioElement {
	webkitKeys?: WebKitMediaKeys;
	webkitSetMediaKeys?(keys: WebKitMediaKeys): void;
}

declare global {
	interface Window {
		WebKitMediaKeys?: WebKitMediaKeysConstructor;
	}
}

class Player {
	now = $state<NowPlaying | null>(null);
	error = $state<string | null>(null);
	positionMs = $state(0);
	signedIn = $state(false);
	buffering = $state(false);

	playlistUri = $state("");
	shuffle = $state(false);
	repeat = $state(false);
	#tracks: Track[] = [];
	#order = $state<number[]>([]);
	#cursor = $state(0);
	#resolving = $state(false);

	get index() { return this.#order[this.#cursor] ?? -1; }
	get canNext() { return this.#cursor + 1 < this.#order.length || this.repeat; }
	get canPrevious() { return this.#cursor > 0 || this.repeat; }

	adjacent(direction: -1 | 1) {
		if (direction === 1 ? !this.canNext : !this.canPrevious) return;
		const count = this.#order.length;
		return this.#tracks[this.#order[(this.#cursor + direction + count) % count]];
	}

	#audio?: WebKitAudio;
	#stream?: WebKitAudio;
	#local?: LocalAudio;
	#outgoing?: LocalAudio;
	#slowUntil = 0;

	#quality(): Quality {
		const { quality, autoQuality } = preferences.values;
		if (autoQuality && performance.now() < this.#slowUntil) return "Low";
		return quality;
	}

	#stall = () => {
		if (this.#audio === this.#stream && this.positionMs > 0 && !this.#audio?.seeking && !this.#audio?.paused) {
			this.#slowUntil = performance.now() + 120_000;
		}
	};

	applyAudioSettings() {
		const { level, mono, equalizer, normalize } = preferences.values;
		const gain = { Quiet: 0.6, Normal: 1, Loud: 1.25 }[level];
		const volume = Math.min(1, this.#volume / 100 * gain);
		if (this.#audio) this.#audio.volume = volume;
		if (this.#outgoing) this.#outgoing.audio.volume = volume;
		this.#local?.update({ mono, equalizer, normalize });
	}

	#stopFade() {
		this.#outgoing?.close();
		this.#outgoing = undefined;
	}

	#closeLocal() {
		this.#stopFade();
		if (this.#local) {
			this.#listen(this.#local.audio, false);
			this.#local.close();
			this.#local = undefined;
			this.#audio = this.#stream;
			if (this.#stream) this.#listen(this.#stream, true);
		}
	}

	#track?: Track;
	#request = 0;
	#source = 0;
	#sessions = new Set<WebKitMediaSession>();
	#sessionAssets = new Set<string>();
	#failed = false;
	#certificate?: Promise<number[]>;
	// The local HLS URL lasts 90s. Keep only four recent manifests, never audio or licenses.
	#prepared = new Map<string, { until: number; quality: Quality; result: ReturnType<typeof resolveMedia> }>();
	#nextPrepared = "";
	#volume = 50;
	#spotifyNow = $state<NowPlaying | null>(null);

	#getCertificate() {
		if (!this.#certificate) {
			const request = fairplayCertificate();
			this.#certificate = request;
			void request.catch(() => {
				if (this.#certificate === request) this.#certificate = undefined;
			});
		}
		return this.#certificate;
	}

	// Share in-flight lookups and reuse recent manifests for quick skips back.
	#lookup(uri: string) {
		const now = performance.now();
		const quality = this.#quality();
		const cached = this.#prepared.get(uri);
		this.#prepared.delete(uri);
		if (cached && cached.quality === quality && cached.until > now) {
			this.#prepared.set(uri, cached);
			return { result: cached.result, prepared: true };
		}
		if (this.#prepared.size >= 4) this.#prepared.delete(this.#prepared.keys().next().value!);
		const result = resolveMedia(uri, quality);
		this.#prepared.set(uri, { until: now + 60_000, quality, result });
		void result.catch(() => {
			if (this.#prepared.get(uri)?.result === result) this.#prepared.delete(uri);
		});
		return { result, prepared: false };
	}

	prepare(track?: Track) {
		if (!preferences.values.preload || !track || !this.signedIn || this.#resolving || this.buffering) return;
		if (isLocal(track.uri) || this.#track?.uri === track.uri) return;
		this.#lookup(track.uri);
	}

	#clearPrepared() {
		this.#prepared.clear();
		this.#nextPrepared = "";
		this.#certificate = undefined;
	}

	#listen(audio: WebKitAudio, active: boolean) {
		const listen = active ? "addEventListener" : "removeEventListener";
		for (const event of ["timeupdate", "durationchange", "play", "playing", "waiting", "pause"]) {
			audio[listen](event, this.#sync);
		}
		audio[listen]("ended", this.#ended);
		audio[listen]("error", this.#onAudioError);
		audio[listen]("stalled", this.#stall);
	}

	start() {
		if (typeof Audio === "undefined") return () => {};
		const audio = new Audio() as WebKitAudio;
		audio.preload = "auto";
		this.#slowUntil = 0;
		this.#stream = this.#audio = audio;
		this.applyAudioSettings();
		this.#listen(audio, true);
		audio.addEventListener("webkitneedkey", (event) => {
			void this.#onNeedKey(audio, event as WebKitNeedKeyEvent);
		});
		const syncSpotify = async () => {
			try {
				const signedIn = await authStatus();
				if (audio !== this.#stream) return;
				if (signedIn !== this.signedIn) {
					this.signedIn = signedIn;
					if (signedIn) void this.#getCertificate();
					else this.#clearPrepared();
				}
				this.#spotifyNow = await nowPlaying();
				if (!this.#track) this.now = this.#spotifyNow;
			} catch (error) {
				this.error = errorText(error);
			}
		};
		void syncSpotify();
		const syncInterval = window.setInterval(() => void syncSpotify(), 1000);
		return () => {
			window.clearInterval(syncInterval);
			this.#clearPrepared();
			this.signedIn = false;
			this.#resetSessions();
			this.buffering = false;
			this.#closeLocal();
			this.#listen(audio, false);
			audio.pause();
			audio.removeAttribute("src");
			audio.load();
			this.#stream = undefined;
			this.#request++;
			this.#resolving = false;
			this.#audio = undefined;
		};
	}

	signedOut() {
		this.#closeLocal();
		preferences.privateSession = false;
		this.signedIn = false;
		this.#request++;
		this.#resolving = false;
		this.#clearPrepared();
		this.#resetSessions();
		this.#track = undefined;
		this.#tracks = [];
		this.#order = [];
		this.#cursor = 0;
		this.playlistUri = "";
		this.repeat = this.shuffle = false;
		this.now = this.#spotifyNow = null;
		this.buffering = false;
		this.positionMs = 0;
		this.#audio?.pause();
		this.#audio?.removeAttribute("src");
		this.#audio?.load();
	}

	play(track: Track) {
		return this.playList("", [track], 0);
	}

	playList(uri: string, tracks: Track[], start?: number) {
		const index = start ?? 0;
		if (!tracks[index]) return;
		this.playlistUri = uri;
		this.#tracks = tracks;
		this.#order = tracks.map((_, i) => i);
		this.#cursor = index;
		this.shuffle = false;
		this.repeat = false;
		return this.#playCurrent(start === undefined ? 1 : 0);
	}

	toggleRepeat() {
		this.repeat = !this.repeat;
		this.#sync();
	}

	toggleShuffle() {
		const current = this.index;
		const order = this.#tracks.map((_, i) => i);
		this.shuffle = !this.shuffle;
		if (this.shuffle) {
			order.splice(current, 1);
			for (let i = order.length - 1; i > 0; i--) {
				const j = Math.floor(Math.random() * (i + 1));
				[order[i], order[j]] = [order[j], order[i]];
			}
			order.unshift(current);
		}
		this.#order = order;
		this.#cursor = order.indexOf(current);
		this.#sync();
	}

	step(direction: -1 | 1) {
		if (direction === 1 ? !this.canNext : !this.canPrevious) return;
		const count = this.#order.length;
		this.#cursor = (this.#cursor + direction + count) % count;
		return this.#playCurrent(direction);
	}

	#ended = () => {
		this.#sync();
		if (this.#resolving || this.#failed || !this.#audio?.ended) return;
		if (this.canNext) {
			if (preferences.values.autoAdvance) void this.step(1);
		} else if (preferences.values.autoplay && this.signedIn && this.#track && !isLocal(this.#track.uri)) {
			void this.#continueArtist(this.#track);
		}
	};

	async #continueArtist(track: Track) {
		const artist = track.artist?.split(", ")[0]?.trim();
		if (!artist) return;
		const request = ++this.#request;
		try {
			const found = await search(artist);
			if (request !== this.#request || !this.#audio?.ended || !preferences.values.autoplay || !this.signedIn || this.canNext) return;
			const seen = new Set(this.#tracks.map(t => t.uri));
			const next = found.filter(t => !seen.has(t.uri) && t.artist.split(", ").includes(artist)
				&& !(preferences.values.hideExplicitSearch && t.explicit));
			if (!next.length) return;
			this.#tracks = [...this.#tracks, ...next];
			this.#order.push(...next.map((_, i) => this.#tracks.length - next.length + i));
			await this.step(1);
		} catch (error) {
			if (request === this.#request) this.error = errorText(error);
		}
	}

	async #playFile(track: Track, fade: number) {
		if (fade && this.#local) {
			this.#stopFade();
			const previous = this.#local;
			this.#outgoing = previous;
			this.#listen(previous.audio, false);
			previous.fadeOut(fade);
			setTimeout(() => {
				if (this.#outgoing === previous) this.#stopFade();
			}, fade * 1000);
		} else {
			this.#closeLocal();
			if (this.#stream) this.#listen(this.#stream, false);
			this.#stream?.pause();
			this.#stream?.removeAttribute("src");
			this.#stream?.load();
		}
		this.#track = track;
		const audio = new Audio();
		this.#audio = audio;
		this.#local = new LocalAudio(audio);
		this.#listen(audio, true);
		this.applyAudioSettings();
		this.positionMs = 0;
		this.#resolving = false;
		this.#publish(false);
		audio.src = track.uri;
		if (fade) this.#local.fadeIn(fade);
		await audio.play();
	}

	// Direct selections report the error. Queue navigation skips only confirmed
	// unavailable tracks, with at most one pass even when repeat is enabled.
	async #playCurrent(direction: -1 | 0 | 1 = 0, remaining = this.#order.length - 1, fade = 0): Promise<void> {
		const track = this.#tracks[this.index];
		// A second selection of the loaded track can use the existing audio element.
		if (this.#track?.uri === track.uri && !this.#failed && !this.#audio?.error) {
			if (this.#resolving) return;
			const audio = this.#audio;
			if (audio?.src) {
				this.error = null;
				if (audio.readyState > 0) audio.currentTime = 0;
				if (audio.paused || audio.ended) this.send({ action: "toggle" });
				this.#sync();
				return;
			}
		}
		const started = performance.now();
		this.#nextPrepared = "";
		const request = ++this.#request;
		this.error = null;
		try {
			if (!this.#audio) throw new Error("The audio player is not ready.");
			this.#resolving = true;
			this.#resetSessions();
			this.#failed = false;
			if (isLocal(track.uri)) {
				await this.#playFile(track, fade);
				return;
			}
			this.#closeLocal();
			this.applyAudioSettings();
			this.#audio.pause();
			if (this.#audio.src || this.#audio.error) {
				this.#audio.removeAttribute("src");
				this.#audio.load();
			}
			void this.#getCertificate();
			const { result, prepared } = this.#lookup(track.uri);
			this.#track = track;
			this.positionMs = 0;
			this.buffering = true;
			this.#publish(false);
			const media = await result;
			const resolved = performance.now();
			if (request !== this.#request) return;
			if (typeof this.#audio.webkitSetMediaKeys !== "function" || !window.WebKitMediaKeys) {
				throw new Error("Protected Spotify playback currently requires macOS FairPlay.");
			}
			this.#resolving = false;
			// Setting src starts native HLS loading. play() can begin as soon as WebKit is ready.
			this.#audio.src = media.playlistUrl;
			this.#publish(false);
			await this.#audio.play();
			if (request === this.#request && !this.#failed) {
				if (preferences.values.saveRecents && !preferences.privateSession) recents.add(track);
				if (import.meta.env?.DEV && import.meta.env.MODE !== "test") {
					console.debug("Marble playback startup", {
						prepared,
						lookupMs: Math.round(resolved - started),
						webKitMs: Math.round(performance.now() - resolved),
					});
				}
			}
		} catch (error) {
			if (request !== this.#request) return;
			const skip = this.#resolving && direction !== 0 && remaining > 0
				&& (direction === 1 ? this.canNext : this.canPrevious)
				&& toAppError(error).kind === "track_unavailable";
			this.#resolving = false;
			if (skip) {
				const count = this.#order.length;
				this.#cursor = (this.#cursor + direction + count) % count;
				return this.#playCurrent(direction, remaining - 1);
			}
			if (!this.#failed && !(error instanceof DOMException && error.name === "AbortError")) {
				this.#fail(errorText(error));
			}
			this.#sync();
		}
	}

	send(action: { action: "toggle" | "seek" | "volume"; value?: number }) {
		const audio = this.#audio;
		if (!audio || !this.#track) return;
		if (action.action === "toggle") {
			this.#stopFade();
			if (this.#resolving) {
				this.#request++;
				this.#resolving = false;
				this.#failed = true;
				this.#sync();
			} else if (this.#failed || audio.error) void this.#playCurrent();
			else if (audio.paused || audio.ended) void audio.play().catch((error: unknown) => (this.error = errorText(error)));
			else audio.pause();
		} else if (action.action === "seek" && action.value !== undefined) {
			audio.currentTime = Math.max(0, action.value / 1000);
		} else if (action.action === "volume" && action.value !== undefined) {
			this.#volume = Math.max(0, Math.min(100, action.value));
			this.applyAudioSettings();
			this.#sync();
		}
	}

	#sync = () => {
		if (this.#resolving) return;
		if (!this.#failed) this.positionMs = Math.round((this.#audio?.currentTime ?? 0) * 1000);
		const audio = this.#audio;
		if (this.#local && this.#track && audio && Number.isFinite(audio.duration)) {
			this.#track.durationMs = Math.round(audio.duration * 1000);
		}
		const active = Boolean(audio && !this.#failed && !audio.error && !audio.paused && !audio.ended);
		this.buffering = active && audio!.readyState < HTMLMediaElement.HAVE_FUTURE_DATA;
		this.#publish(active && !this.buffering);

		if (!audio || !active || this.buffering || !this.canNext || audio.seeking) return;
		const remaining = audio.duration - audio.currentTime;
		if (this.#local) {
			if (preferences.values.crossfade && preferences.values.autoAdvance && !this.#outgoing
				&& remaining > 0 && remaining <= 3 && audio.duration > 6 && this.adjacent(1)?.uri !== this.#track?.uri) {
				this.#cursor = (this.#cursor + 1) % this.#order.length;
				void this.#playCurrent(1, this.#order.length - 1, remaining);
			}
			return;
		}
		// An early preload expires before most songs finish. Wait until the last five seconds.
		if (!preferences.values.autoAdvance || !preferences.values.preload || !(remaining > 0 && remaining <= 5)) {
			this.#nextPrepared = "";
			return;
		}
		const next = this.adjacent(1);
		if (next && this.#nextPrepared !== next.uri) {
			this.#nextPrepared = next.uri;
			this.prepare(next);
		}
	};

	#publish(playing: boolean) {
		if (!this.#track) {
			this.now = this.#spotifyNow;
			return;
		}
		this.now = {
			track: this.#track,
			playing,
			positionMs: this.positionMs,
			volume: this.#volume,
			shuffle: this.shuffle,
			repeat: this.repeat,
		};
	}

	#resetSessions() {
		this.#source++;
		for (const session of this.#sessions) session.close();
		this.#sessions.clear();
		this.#sessionAssets.clear();
	}

	#fail(message: string) {
		if (this.#failed) return;
		this.#failed = true;
		if (this.#track) this.#prepared.delete(this.#track.uri);
		this.error = message;
		this.#stopFade();
		this.#audio?.pause();
		this.#resetSessions();
		this.#sync();
	}

	#onAudioError = () => {
		if (this.#resolving) return;
		const code = this.#audio?.error?.code;
		if (code === 3 && this.#sessions.size && !this.positionMs) {
			this.#fail("WebKit could not decode the protected audio during FairPlay startup (media error 3).");
		} else if (code) {
			this.#fail(`Audio playback failed (media error ${code}).`);
		}
	};

	async #onNeedKey(audio: WebKitAudio, event: WebKitNeedKeyEvent) {
		if (this.#failed || this.#resolving || audio !== this.#audio) return;
		const source = this.#source;
		try {
			const init = new Uint8Array(event.initData);
			const view = new DataView(init.buffer, init.byteOffset, init.byteLength);
			const uri =
				init.byteLength > 4 && view.getUint32(0, true) + 4 === init.byteLength
					? new TextDecoder("utf-16le").decode(init.subarray(4))
					: "";
			const assetId = /^skd:\/\/([0-9a-fA-F]+)$/.exec(uri)?.[1];
			if (!assetId) throw new Error("The FairPlay request did not include a track key.");
			// WebKit can signal the same asset again while the first event is awaiting the certificate.
			if (this.#sessionAssets.has(assetId)) return;
			this.#sessionAssets.add(assetId);
			const certificate = new Uint8Array(await this.#getCertificate());
			if (source !== this.#source) return;
			const asset = new Uint8Array(assetId.length * 2);
			const assetView = new DataView(asset.buffer);
			for (let index = 0; index < assetId.length; index += 1) {
				assetView.setUint16(index * 2, assetId.charCodeAt(index), true);
			}
			const data = new Uint8Array(init.length + 4 + asset.length + 4 + certificate.length);
			const dataView = new DataView(data.buffer);
			let offset = 0;
			data.set(init, offset);
			offset += init.length;
			dataView.setUint32(offset, asset.length, true);
			offset += 4;
			data.set(asset, offset);
			offset += asset.length;
			dataView.setUint32(offset, certificate.length, true);
			offset += 4;
			data.set(certificate, offset);

			if (!audio.webkitKeys) {
				audio.webkitSetMediaKeys?.(new window.WebKitMediaKeys!("com.apple.fps.1_0"));
			}
			const session = audio.webkitKeys?.createSession("video/mp4", data);
			if (!session) throw new Error("WebKit could not create a FairPlay session.");
			this.#sessions.add(session);
			const pending = new Set<Uint8Array>();
			session.addEventListener("webkitkeymessage", async (message) => {
				if (source !== this.#source) return;
				const challenge = new Uint8Array((message as WebKitKeyMessageEvent).message);
				for (const sent of pending) {
					if (sent.length === challenge.length && sent.every((value, i) => value === challenge[i])) return;
				}
				pending.add(challenge);
				try {
					const license = new Uint8Array(await fairplayLicense(challenge));
					if (source !== this.#source) return;
					if (!license.length) throw new Error("Spotify returned an empty license.");
					session.update(license);
				} catch (error) {
					if (source !== this.#source) return;
					const reason = errorText(error);
					this.#fail(toAppError(error).kind === "playback_limited" ? reason : `FairPlay license failed — ${reason}`);
				} finally {
					pending.delete(challenge);
				}
			});
			session.addEventListener("webkitkeyerror", () => {
				if (source === this.#source) this.#fail("WebKit could not use the FairPlay key for this track.");
			});
		} catch (error) {
			if (source === this.#source) this.#fail(errorText(error));
		}
	}
}

export const player = new Player();
