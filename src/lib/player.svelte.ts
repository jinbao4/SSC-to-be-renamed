import {
	authStatus,
	errorText,
	fairplayCertificate,
	fairplayLicense,
	nowPlaying,
	resolveMedia,
} from "./api";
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

	#audio?: WebKitAudio;
	#track?: Track;
	#playlistUrl?: string;
	#certificate?: Promise<number[]>;
	#volume = 50;
	#spotifyNow = $state<NowPlaying | null>(null);

	start() {
		if (typeof Audio === "undefined") return () => {};
		const audio = new Audio() as WebKitAudio;
		audio.preload = "none";
		audio.volume = this.#volume / 100;
		audio.addEventListener("timeupdate", this.#sync);
		audio.addEventListener("durationchange", this.#sync);
		audio.addEventListener("play", this.#sync);
		audio.addEventListener("pause", this.#sync);
		audio.addEventListener("ended", this.#sync);
		audio.addEventListener("error", this.#onAudioError);
		audio.addEventListener("webkitneedkey", (event) => {
			void this.#onNeedKey(audio, event as WebKitNeedKeyEvent);
		});
		this.#audio = audio;
		const syncSpotify = async () => {
			try {
				this.signedIn = await authStatus();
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
			audio.pause();
			audio.removeAttribute("src");
			audio.load();
			audio.removeEventListener("timeupdate", this.#sync);
			audio.removeEventListener("durationchange", this.#sync);
			audio.removeEventListener("play", this.#sync);
			audio.removeEventListener("pause", this.#sync);
			audio.removeEventListener("ended", this.#sync);
			audio.removeEventListener("error", this.#onAudioError);
			if (this.#playlistUrl) URL.revokeObjectURL(this.#playlistUrl);
			this.#audio = undefined;
		};
	}

	async play(track: Track) {
		this.error = null;
		try {
			if (!this.#audio) throw new Error("The audio player is not ready.");
			const media = await resolveMedia(track.uri);
			if (typeof this.#audio.webkitSetMediaKeys !== "function" || !window.WebKitMediaKeys) {
				throw new Error("Protected Spotify playback currently requires macOS FairPlay.");
			}
			this.#track = track;
			this.#audio.pause();
			if (this.#playlistUrl) URL.revokeObjectURL(this.#playlistUrl);
			this.#playlistUrl = URL.createObjectURL(
				new Blob([media.manifest], { type: "application/vnd.apple.mpegurl" }),
			);
			this.#audio.src = this.#playlistUrl;
			this.#audio.load();
			this.#publish(false);
			await this.#audio.play();
		} catch (error) {
			this.error = errorText(error);
			this.#publish(false);
		}
	}

	send(action: { action: "toggle" | "seek" | "volume"; value?: number }) {
		const audio = this.#audio;
		if (!audio || !this.#track) return;
		if (action.action === "toggle") {
			if (audio.paused) void audio.play().catch((error: unknown) => (this.error = errorText(error)));
			else audio.pause();
		} else if (action.action === "seek" && action.value !== undefined) {
			audio.currentTime = Math.max(0, action.value / 1000);
		} else if (action.action === "volume" && action.value !== undefined) {
			this.#volume = Math.max(0, Math.min(100, action.value));
			audio.volume = this.#volume / 100;
			this.#sync();
		}
	}

	#sync = () => {
		this.positionMs = Math.round((this.#audio?.currentTime ?? 0) * 1000);
		this.#publish(Boolean(this.#audio && !this.#audio.paused && !this.#audio.ended));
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
			shuffle: false,
			repeat: false,
		};
	}

	#onAudioError = () => {
		if (this.#audio?.error) {
			this.error = `Audio playback failed (media error ${this.#audio.error.code}).`;
		}
		this.#sync();
	};

	async #onNeedKey(audio: WebKitAudio, event: WebKitNeedKeyEvent) {
		try {
			const init = new Uint8Array(event.initData);
			const view = new DataView(init.buffer, init.byteOffset, init.byteLength);
			const uri =
				init.byteLength > 4 && view.getUint32(0, true) + 4 === init.byteLength
					? new TextDecoder("utf-16le").decode(init.subarray(4))
					: "";
			const assetId = /^skd:\/\/([0-9a-fA-F]+)$/.exec(uri)?.[1];
			if (!assetId) throw new Error("The FairPlay request did not include a track key.");
			this.#certificate ??= fairplayCertificate();
			const certificate = new Uint8Array(await this.#certificate);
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
			session.addEventListener("webkitkeymessage", async (message) => {
				const challenge = new Uint8Array((message as WebKitKeyMessageEvent).message);
				const license = new Uint8Array(await fairplayLicense(challenge));
				session.update(license);
			});
			session.addEventListener("webkitkeyerror", () => {
				this.error = "Spotify rejected the FairPlay license for this track.";
			});
		} catch (error) {
			this.error = errorText(error);
		}
	}
}

export const player = new Player();
