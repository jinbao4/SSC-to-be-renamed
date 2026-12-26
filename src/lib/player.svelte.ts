import {
	authStatus,
	errorText,
	fairplayCertificate,
	fairplayLicense,
	nowPlaying,
	resolveMedia,
	resolveEpisode,
	search,
	toAppError,
} from "./api";
import { isLocal } from "./localFiles.svelte";
import { LocalAudio } from "./localAudio";
import { preferences, type Quality } from "./preferences.svelte";
import { recents } from "./recents.svelte";
import { Queue } from "./queue";
import { PlaybackMemory } from "./resume";
import type { NowPlaying, Playlist, Track } from "./types";

const episode = (uri?: string) => !!uri?.startsWith("spotify:episode:");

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

function savedVolume() {
	try {
		const value = Number(localStorage.getItem("ssc:volume") ?? 50);
		if (Number.isFinite(value) && value >= 0 && value <= 100) return value;
	} catch { /* Storage is optional. */ }
	return 50;
}

// Each song that loads uses one of the few licenses Spotify allows. A single
// skip loads at once. Skips in quick succession wait, so the songs passed over
// don't ask for one.
const QUICK_SKIP_MS = 1000;
const SKIP_PAUSE_MS = 500;
// The active Spotify song occupies one of the five slots.
const MAX_STREAMS = 5;
interface LoadedSong {
	audio: WebKitAudio;
	sessions: Set<WebKitMediaSession>;
	assets: Set<string>;
	source: number;
}

const SESSION_NOTICE = "Your Spotify session ended. Sign in again to continue.";

class Player {
	now = $state<NowPlaying | null>(null);
	error = $state<string | null>(null);
	positionMs = $state(0);
	signedIn = $state(false);
	checkingSession = $state(true);
	#authGeneration = 0;
	sessionInterrupted = $state(false);
	buffering = $state(false);

	#queue = $state(new Queue());
	#cleared = $state<{ before: Queue; after: Queue; repeat: boolean } | null>(null);
	#resolving = $state(false);
	#parked = $state(false);
	#memory = new PlaybackMemory();
	#account: string | null = null;
	#privateQueue = false;
	repeat = $state(false);

	get queue() { return this.#queue; }
	get canUndoClear() { return this.#cleared?.after === this.#queue; }
	get parked() { return this.#parked; }
	get playlistUri() { return this.#queue.uri; }
	get shuffle() { return this.#queue.shuffled; }
	get index() { return this.#queue.current?.sourceIndex ?? -1; }
	get canNext() { return this.#queue.adjacent(1, this.repeat) >= 0; }
	/** Whether Next does something. With autoplay on, it finds another song after the last one. */
	get canSkip() { return !this.#looping && (this.canNext || this.#canContinue); }
	get canGoBack() { return !this.#looping && this.canPrevious; }
	/** A single song on repeat only ever leads back to itself. */
	get #looping() { return this.repeat && this.#queue.items.length < 2; }
	get #canContinue() {
		const track = this.#queue.current?.track;
		return preferences.values.autoplay && this.signedIn && !this.sessionInterrupted
			&& !!track?.artist && !isLocal(track.uri) && !episode(track.uri);
	}
	get canPrevious() { return this.#queue.adjacent(-1, this.repeat) >= 0; }

	// Wait for the confirmed profile. Do not overwrite a selection the user
	// made while the profile was loading, or start playback just by launching.
	connectAccount(account: string) {
		if (!account || !this.signedIn) return;
		this.sessionInterrupted = false;
		if (this.#account === account) return;
		if (this.#account) this.#resetPlayback();
		this.#account = account;
		if (!preferences.values.rememberQueue || preferences.privateSession) return;
		if (this.#queue.current) {
			this.checkpoint();
			return;
		}
		const saved = this.#memory.load(account);
		if (!saved) return;
		this.#queue = saved.queue;
		this.#track = saved.queue.current.track;
		this.#parked = true;
		this.repeat = saved.repeat;
		this.positionMs = saved.positionMs;
		this.#publish(false);
	}

	updateHistorySettings() {
		if (!preferences.values.rememberQueue) this.#memory.clear();
		if (preferences.privateSession) this.#privateQueue = true;
		else this.checkpoint();
	}

	#save(flush = false) {
		if (!this.#account || this.#privateQueue || !preferences.values.rememberQueue ||
			preferences.privateSession || !this.#track || isLocal(this.#track.uri) ||
			this.#queue.current?.track !== this.#track) return;
		this.#memory.save(this.#account, {
			queue: this.#queue, repeat: this.repeat, positionMs: this.positionMs,
		}, flush);
	}

	// Read the actual playhead on pause/quit, not the last whole-second
	// slider value. During a pending seek the saved position is authoritative.
	checkpoint(stop = false) {
		const audio = this.#audio;
		if (stop) {
			this.#stopFade();
			audio?.pause();
		}
		if (audio && !this.#parked && !this.#resolving && !this.#restoreSeek && !this.#failed &&
			!audio.seeking && audio.readyState > 0 && Number.isFinite(audio.currentTime)) {
			this.positionMs = Math.round(audio.currentTime * 1000);
		}
		this.#save(true);
	}

	#onHide = () => this.checkpoint();
	#onQuit = () => {
		this.checkpoint(true);
		this.#resetPlayback();
	};

	adjacent(direction: -1 | 1) {
		return this.#queue.items[this.#queue.adjacent(direction, this.repeat)]?.track;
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
	#sources = 0;
	#recent = new Map<string, LoadedSong>();
	#playedStream = false;
	#sessions = new Set<WebKitMediaSession>();
	#sessionAssets = new Set<string>();
	#failed = $state(false);
	#retryAt = 0;
	// A refusal without Retry-After needs an explicit Play until an unlock succeeds.
	#estimated = $state(false);
	#interruptedSong?: { uri: string; positionMs: number };
	#lastSkip = -Infinity;
	#remainingWait = $state(0);
	#waiting = $state<"auto" | "paused" | null>(null);
	#automaticAttempts = 0;
	#pausedByUser = false;
	// The song asked for its license while paused. WebKit only asks once per load.
	#missedKey = false;
	#restoreSeek = false;

	/** Only counts down a wait that Spotify gave. */
	get retrySeconds() { return this.#waiting && !this.#estimated ? this.#remainingWait : 0; }
	get readyToTry() { return this.#estimated && this.#waiting === "paused"; }
	get autoResume() { return this.#waiting === "auto"; }

	// Rust enforces a wait that Spotify gave, even across restarts. Check it here
	// too, before changing the queue or pausing a loaded song.
	#rememberLimit(error: unknown) {
		const reason = toAppError(error);
		if (reason.kind !== "playback_limited") return;
		const { seconds, estimated } = reason.message;
		const deadline = Date.now() + seconds * 1000;
		if (estimated && !this.#estimated && Date.now() < this.#retryAt) return;
		if (deadline >= this.#retryAt || (this.#estimated && !estimated)) {
			this.#retryAt = deadline;
			this.#estimated = estimated;
		}
		this.#updateWait();
	}

	#updateWait() {
		this.#remainingWait = Math.max(0, Math.ceil((this.#retryAt - Date.now()) / 1000));
	}

	// Only an interrupted foreground request arms playback. A speculative
	// lookup can extend the cooldown without starting a song on its own.
	#requestFailed(error: unknown, prefix = "") {
		if (this.#failed) return;
		const reason = toAppError(error);
		if (reason.kind === "session_ended") {
			this.#interruptSession(true);
			return;
		}
		if (reason.kind !== "playback_limited") {
			this.#fail(prefix + errorText(error));
			return;
		}
		this.#rememberLimit(error);
		if (this.#sessions.size) this.checkpoint();
		if (this.#estimated && this.#track) {
			this.#interruptedSong = { uri: this.#track.uri, positionMs: this.positionMs };
		}
		// Trying again by itself has never worked without a wait from Spotify, so leave it to the user.
		this.#waiting = this.#estimated || this.#pausedByUser || this.#automaticAttempts >= 3 ? "paused" : "auto";
		const message = this.#estimated ? ""
			: this.autoResume ? " Playback will resume automatically." : " Press Play after the wait.";
		this.#fail(errorText(error) + message);
	}

	#seekOnMetadata = () => {
		const audio = this.#audio;
		if (!this.#restoreSeek || !audio || this.#failed || this.#resolving) return;
		this.#restoreSeek = false;
		const seconds = this.positionMs / 1000;
		audio.currentTime = Number.isFinite(audio.duration) ? Math.min(seconds, audio.duration) : seconds;
	};

	// Local files play without an account.
	#needsSignIn(track: Track) {
		return this.sessionInterrupted && !isLocal(track.uri);
	}

	#blocked(track: Track) {
		if (this.#needsSignIn(track)) {
			if (!this.signedIn) this.error = SESSION_NOTICE;
			return true;
		}
		if (this.#estimated || this.autoResume || isLocal(track.uri) || episode(track.uri) || this.#hasSong(track.uri) || Date.now() >= this.#retryAt) return false;
		if (!this.#failed && this.#track?.uri === track.uri && this.#audio?.src && !this.#audio.error) return false;
		this.error = errorText({ kind: "playback_limited", message: {
			seconds: Math.ceil((this.#retryAt - Date.now()) / 1000), estimated: false,
		} });
		return true;
	}
	#certificate?: Promise<number[]>;
	// The local HLS URL lasts 90s. Keep only four recent manifests, never audio or licenses.
	#prepared = new Map<string, { until: number; quality: Quality; result: ReturnType<typeof resolveMedia> }>();
	#nextPrepared = "";
	#continuing = false;
	#volume = $state(savedVolume());
	get volume() { return this.#volume; }
	#spotifyNow = $state<NowPlaying | null>(null);

	#getCertificate() {
		if (!this.#certificate) {
			const request = fairplayCertificate();
			this.#certificate = request;
			void request.catch((error) => {
				this.#rememberLimit(error);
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
		void result.catch((error) => {
			this.#rememberLimit(error);
			if (this.#prepared.get(uri)?.result === result) this.#prepared.delete(uri);
		});
		return { result, prepared: false };
	}

	prepare(track?: Track) {
		if (this.sessionInterrupted || this.#estimated || Date.now() < this.#retryAt) return;
		if (!preferences.values.preload || !track || !this.signedIn || this.#resolving || this.buffering) return;
		if (isLocal(track.uri) || episode(track.uri) || this.#track?.uri === track.uri || this.#hasSong(track.uri)) return;
		this.#lookup(track.uri);
	}

	#clearPrepared() {
		this.#prepared.clear();
		this.#nextPrepared = "";
		this.#certificate = undefined;
	}

	#newStream() {
		const audio = new Audio() as WebKitAudio;
		audio.preload = "auto";
		audio.addEventListener("webkitneedkey", (event) => {
			void this.#onNeedKey(audio, event as WebKitNeedKeyEvent);
		});
		this.#listen(audio, true);
		return audio;
	}

	#hasSong(uri: string) {
		const song = this.#recent.get(uri);
		return !!song && !song.audio.error && !!song.audio.src;
	}

	#release(uri: string) {
		const song = this.#recent.get(uri);
		if (!song) return;
		this.#recent.delete(uri);
		for (const session of song.sessions) session.close();
		song.audio.removeAttribute("src");
		song.audio.load();
	}

	#clearRecent() {
		for (const uri of this.#recent.keys()) this.#release(uri);
	}

	// Keep the original paused element and its live WebKit sessions together.
	// Inactive elements cannot advance the queue or change the playhead.
	#switchStream(uri?: string) {
		const stream = this.#stream;
		const current = this.#track?.uri;
		const back = uri && this.#hasSong(uri) ? this.#recent.get(uri) : undefined;
		if (uri) {
			if (back) this.#recent.delete(uri);
			else this.#release(uri);
		}
		const keep = stream && current && current !== uri && stream === this.#audio
			&& !isLocal(current) && !episode(current) && !this.#failed && !this.sessionInterrupted && !stream.error
			&& stream.readyState > 0 && this.#sessions.size > 0 && (stream.currentTime > 0 || this.#playedStream);
		if (keep) {
			this.#listen(stream, false);
			stream.pause();
			this.#release(current);
			this.#recent.set(current, {
				audio: stream, sessions: this.#sessions, assets: this.#sessionAssets, source: this.#source,
			});
			this.#sessions = new Set();
			this.#sessionAssets = new Set();
		} else if (stream && back) {
			this.#listen(stream, false);
			stream.pause();
			stream.removeAttribute("src");
			stream.load();
		}
		this.#resetSessions();
		if (back) {
			this.#source = back.source;
			this.#sessions = back.sessions;
			this.#sessionAssets = back.assets;
			this.#audio = this.#stream = back.audio;
			this.#listen(back.audio, true);
			this.#playedStream = true;
		} else if (keep) {
			this.#audio = this.#stream = this.#newStream();
		}
		return !!back;
	}

	#listen(audio: WebKitAudio, active: boolean) {
		const listen = active ? "addEventListener" : "removeEventListener";
		for (const event of ["timeupdate", "durationchange", "play", "playing", "waiting", "pause"]) {
			audio[listen](event, this.#sync);
		}
		audio[listen]("ended", this.#ended);
		audio[listen]("loadedmetadata", this.#seekOnMetadata);
		audio[listen]("error", this.#onAudioError);
		audio[listen]("stalled", this.#stall);
	}

	/** Where the song is right now. `positionMs` only updates a few times a second. */
	playheadMs(): number | null {
		const audio = this.#audio;
		if (!this.#track || this.#parked || this.#waiting || !audio || audio.readyState === 0 || audio.seeking || this.#restoreSeek) return null;
		return audio.currentTime * 1000;
	}

	start() {
		if (typeof Audio === "undefined") return () => {};
		let live = true;
		this.#retryAt = 0;
		this.#estimated = false;
		this.#updateWait();
		this.#slowUntil = 0;
		this.#lastSkip = -Infinity;
		this.#stream = this.#audio = this.#newStream();
		this.applyAudioSettings();
		window.addEventListener?.("pagehide", this.#onQuit);
		window.addEventListener?.("ssc-quit", this.#onQuit);
		if (typeof document !== "undefined") document.addEventListener("visibilitychange", this.#onHide);
		this.checkingSession = true;
		let checking = false;
		const syncSpotify = async () => {
			this.#updateWait();
			if (checking) return;
			checking = true;
			const generation = this.#authGeneration;
			const current = () => live && generation === this.#authGeneration;
			try {
				const signedIn = await authStatus();
				if (!current()) return;
				if (!signedIn && this.signedIn) {
					this.#interruptSession();
					return;
				}
				if (signedIn && !this.signedIn) {
					this.signedIn = true;
					if (this.error === SESSION_NOTICE) this.error = null;
					// An account-bound queue stays parked until the profile is verified.
					if (!this.#account) this.sessionInterrupted = false;
				}
				if (signedIn && this.autoResume && Date.now() >= this.#retryAt && this.#track) {
					this.#automaticAttempts++;
					void this.#playCurrent();
				}
				// The embedded player is only relevant before Marble starts its own track.
				if (!signedIn || this.#track) return;
				const now = await nowPlaying();
				if (!current() || this.#track) return;
				this.now = this.#spotifyNow = now;
			} catch (error) {
				if (current()) this.error = errorText(error);
			} finally {
				if (current()) this.checkingSession = false;
				checking = false;
			}
		};
		void syncSpotify();
		const syncInterval = window.setInterval(() => void syncSpotify(), 1000);
		return () => {
			this.checkpoint(true);
			live = false;
			window.removeEventListener?.("pagehide", this.#onQuit);
			window.removeEventListener?.("ssc-quit", this.#onQuit);
			if (typeof document !== "undefined") document.removeEventListener("visibilitychange", this.#onHide);
			window.clearInterval(syncInterval);
			this.#account = null;
			this.sessionInterrupted = false;
			this.signedIn = false;
			this.#resetPlayback();
			if (this.#stream) this.#listen(this.#stream, false);
			this.#stream = undefined;
			this.#audio = undefined;
		};
	}

	// An involuntary session loss is not a logout. A song that's already unlocked
	// plays to its end. Otherwise it's parked where it was. `refused` means the
	// current song is the one that couldn't load.
	#interruptSession(refused = false) {
		if (this.sessionInterrupted && !this.signedIn && (!refused || this.#parked)) return;
		const audio = this.#stream;
		const unlocked = !refused && audio && audio === this.#audio && !this.#parked && !this.#failed
			&& !this.#resolving && !this.#waiting && !audio.error && audio.readyState > 0
			&& audio.currentTime > 0 && this.#sessions.size > 0;
		this.sessionInterrupted = true;
		this.#authGeneration++;
		this.signedIn = false;
		this.checkingSession = false;
		this.#waiting = null;
		this.#automaticAttempts = 0;
		this.#clearPrepared();
		this.#clearRecent();
		this.#spotifyNow = null;
		this.error = SESSION_NOTICE;
		if (unlocked) return;
		if (!this.#track || !isLocal(this.#track.uri)) {
			this.checkpoint();
			this.#request++;
			this.#parked = Boolean(this.#track);
			this.#failed = false;
			this.#resolving = false;
			this.buffering = false;
			this.#stream?.pause();
			this.#publish(false);
		}
		this.#resetSessions();
		this.#stream?.removeAttribute("src");
		this.#stream?.load();
	}

	signedOut() {
		this.sessionInterrupted = false;
		this.#account = null;
		this.#memory.clear();
		this.#authGeneration++;
		this.checkingSession = false;
		preferences.privateSession = false;
		this.signedIn = false;
		this.#resetPlayback();
	}

	#resetPlayback() {
		this.#waiting = null;
		this.#privateQueue = false;
		this.#interruptedSong = undefined;
		this.error = null;
		this.#closeLocal();
		this.#request++;
		this.#resolving = false;
		this.#clearPrepared();
		this.#clearRecent();
		this.#resetSessions();
		this.#track = undefined;
		this.#queue = new Queue();
		this.#cleared = null;
		this.#parked = false;
		this.#failed = false;
		this.repeat = false;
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

	playList(uri: string, tracks: Track[], start?: number, playlist: Playlist | null = null) {
		const index = start ?? 0;
		if (!tracks[index] || this.#blocked(tracks[index])) return;
		this.#privateQueue = preferences.privateSession;
		this.#queue = Queue.from(tracks, index, uri, playlist);
		this.#cleared = null;
		this.repeat = false;
		return this.#playCurrent(start === undefined ? 1 : 0);
	}

	enqueue(track: Track, next = false) {
		const empty = !this.#queue.current;
		if (empty || preferences.privateSession) this.#privateQueue = preferences.privateSession;
		this.#queue = this.#queue.add([track], next);
		// Queuing a song never starts a stream. Play is an explicit action.
		if (empty) {
			this.#track = track;
			this.positionMs = 0;
			this.#parked = true;
			this.#publish(false);
		}
		this.#nextPrepared = "";
		this.#save(true);
	}

	moveQueued(from: number, to: number) {
		this.#queue = this.#queue.move(from, to);
		this.#nextPrepared = "";
		this.#save(true);
	}

	removeQueued(at: number) {
		this.#queue = this.#queue.remove(at);
		this.#nextPrepared = "";
		this.#save(true);
	}

	clearUpcoming() {
		if (!this.#queue.remaining) return;
		const before = this.#queue;
		this.#queue = before.clearUpcoming();
		this.#cleared = { before, after: this.#queue, repeat: this.repeat };
		this.#nextPrepared = "";
		this.repeat = false;
		this.#sync();
		this.#save(true);
	}

	undoClear() {
		if (!this.#cleared || !this.canUndoClear) return;
		this.#queue = this.#cleared.before;
		this.repeat = this.#cleared.repeat;
		this.#cleared = null;
		this.#sync();
		this.#save(true);
	}

	jumpTo(at: number) {
		const selected = this.#queue.items[at];
		if (!selected || this.#blocked(selected.track)) return;
		if (at === this.#queue.cursor) return this.send({ action: "toggle" });
		this.#queue = this.#queue.at(at);
		return this.#navigate(0, false);
	}

	toggleRepeat() {
		if (!this.#queue.current) return;
		this.repeat = !this.repeat;
		this.#sync();
		this.#save(true);
	}

	toggleShuffle() {
		this.#queue = this.#queue.toggleShuffle();
		this.#nextPrepared = "";
		this.#sync();
		this.#save(true);
	}

	step(direction: -1 | 1, skipped = true) {
		const next = this.adjacent(direction);
		if (!next || this.#blocked(next)) return;
		this.#queue = this.#queue.at(this.#queue.adjacent(direction, this.repeat));
		const now = performance.now();
		const quick = skipped && now - this.#lastSkip < QUICK_SKIP_MS;
		if (skipped) this.#lastSkip = now;
		return this.#navigate(direction, quick);
	}

	#navigate(direction: -1 | 0 | 1, quick: boolean) {
		const track = this.#queue.current.track;
		const loaded = this.#track?.uri === track.uri && !this.#failed && !this.#parked
			&& this.#audio?.src && !this.#audio.error;
		if (!this.#estimated || loaded || isLocal(track.uri) || episode(track.uri) || this.#hasSong(track.uri)) {
			return this.#playCurrent(direction, undefined, 0, quick);
		}

		// A skip selects a song. Only Play may try an unconfirmed unlock.
		this.#request++;
		this.#resolving = true;
		this.#closeLocal();
		this.#switchStream();
		this.#stream?.pause();
		if (this.#stream?.src) {
			this.#stream.removeAttribute("src");
			this.#stream.load();
		}
		this.#track = track;
		this.positionMs = this.#interruptedSong?.uri === track.uri ? this.#interruptedSong.positionMs : 0;
		this.#waiting = "paused";
		this.#parked = true;
		this.#failed = false;
		this.#resolving = false;
		this.buffering = false;
		this.error = null;
		this.#publish(false);
	}

	#ended = () => {
		this.#sync();
		if (this.#resolving || this.#failed || !this.#audio?.ended) return;
		const next = this.adjacent(1);
		if (next && this.#needsSignIn(next)) {
			if (!preferences.values.autoAdvance) return;
			// Do not associate the finished song's stream with the parked selection.
			this.#resetSessions();
			// Have the next song ready for when the user has signed in again.
			this.#queue = this.#queue.at(this.#queue.adjacent(1, this.repeat));
			this.#track = next;
			this.positionMs = 0;
			this.#parked = true;
			this.#publish(false);
			return;
		}
		if (this.canNext) {
			if (preferences.values.autoAdvance) void this.step(1, false);
		} else if (this.#canContinue) {
			void this.#continueArtist(false);
		}
	};

	/** The Next button. */
	skip() {
		if (!this.canSkip) return;
		return this.canNext ? this.step(1) : this.#continueArtist(true);
	}

	// Add more songs by the same artist and play the first. The song that's on keeps playing meanwhile.
	async #continueArtist(skipped: boolean) {
		const artist = this.#queue.current?.track.artist.split(", ")[0]?.trim();
		if (!artist || this.#continuing) return;
		const queue = this.#queue;
		const request = this.#request;
		this.#continuing = true;
		try {
			const found = await search(artist);
			// Anything the user did in the meantime wins.
			if (request !== this.#request || queue !== this.#queue || !this.#canContinue || (!skipped && !this.#audio?.ended)) return;
			const seen = new Set(this.#queue.items.map(({ track }) => track.uri));
			const next = found.filter(t => !seen.has(t.uri) && t.artist.split(", ").includes(artist)
				&& !(preferences.values.hideExplicitSearch && t.explicit));
			if (!next.length) {
				if (skipped) this.error = `Couldn’t find another song by ${artist}.`;
				return;
			}
			this.#queue = this.#queue.add(next);
			void this.step(1, false);
		} catch (error) {
			if (request === this.#request) this.error = errorText(error);
		} finally {
			this.#continuing = false;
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
	async #playCurrent(direction: -1 | 0 | 1 = 0, remaining = this.#queue.items.length - 1, fade = 0, quick = false): Promise<void> {
		const track = this.#queue.current?.track;
		if (!track || this.#needsSignIn(track)) return;
		const restoring = (this.#parked || this.#waiting !== null) && this.#track?.uri === track.uri;
		this.#parked = false;
		if (!restoring) this.#automaticAttempts = 0;
		// Picking a different song during the countdown replaces the pending
		// selection. It must not make another request or inherit the old seek.
		if (this.autoResume && !this.#estimated && Date.now() < this.#retryAt && !isLocal(track.uri) && !episode(track.uri) && !this.#hasSong(track.uri)) {
			this.#track = track;
			if (!restoring) this.positionMs = 0;
			this.#publish(false);
			return;
		}
		this.#waiting = null;
		this.#pausedByUser = false;
		this.#missedKey = false;
		// A second selection of the loaded track can use the existing audio element.
		if (!restoring && this.#track?.uri === track.uri && !this.#failed && !this.#audio?.error) {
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
		this.#nextPrepared = "";
		const request = ++this.#request;
		this.error = null;
		try {
			if (!this.#audio) throw new Error("The audio player is not ready.");
			this.#resolving = true;
			if (isLocal(track.uri)) {
				this.#switchStream();
				this.#failed = false;
				await this.#playFile(track, fade);
				return;
			}
			this.#closeLocal();
			const reused = this.#switchStream(track.uri);
			this.#failed = false;
			this.applyAudioSettings();
			if (reused) {
				this.#track = track;
				if (!restoring) this.positionMs = 0;
				this.#audio.currentTime = this.positionMs / 1000;
				this.#resolving = false;
				this.#publish(false);
				await this.#audio.play();
				if (request === this.#request && !this.#failed) this.#played(track);
				return;
			}
			this.#audio.pause();
			if (this.#audio.src || this.#audio.error) {
				this.#audio.removeAttribute("src");
				this.#audio.load();
			}
			this.#track = track;
			if (!restoring) this.positionMs = 0;
			this.#restoreSeek = this.positionMs > 0;
			this.buffering = true;
			this.#publish(false);
			if (quick) {
				await new Promise((done) => setTimeout(done, SKIP_PAUSE_MS));
				if (request !== this.#request) return;
			}
			if (episode(track.uri)) {
				const url = await resolveEpisode(track);
				if (request !== this.#request) return;
				this.#resolving = false;
				this.#audio.src = url;
				this.#publish(false);
				await this.#audio.play();
				if (request === this.#request && !this.#failed) this.#played(track);
				return;
			}
			const started = performance.now();
			void this.#getCertificate();
			const { result, prepared } = this.#lookup(track.uri);
			const media = await result;
			const resolved = performance.now();
			if (request !== this.#request) return;
			if (typeof this.#audio.webkitSetMediaKeys !== "function" || !window.WebKitMediaKeys) {
				throw new Error("Protected Spotify playback currently requires macOS FairPlay.");
			}
			this.#resolving = false;
			// Setting src starts native HLS loading. play() can begin as soon as WebKit is ready.
			// Reserve the fifth slot only once a new stream is ready to load.
			if (this.#recent.size >= MAX_STREAMS) {
				const oldest = this.#recent.keys().next().value;
				if (oldest !== undefined) this.#release(oldest);
			}
			this.#audio.src = media.playlistUrl;
			this.#publish(false);
			await this.#audio.play();
			if (request === this.#request && !this.#failed) {
				this.#played(track);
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
			const skip = this.#resolving && !episode(track.uri) && direction !== 0 && remaining > 0
				&& (direction === 1 ? this.canNext : this.canPrevious)
				&& toAppError(error).kind === "track_unavailable";
			this.#resolving = false;
			if (skip) {
				this.#queue = this.#queue.at(this.#queue.adjacent(direction, this.repeat));
				return this.#playCurrent(direction, remaining - 1);
			}
			if (!this.#failed && !(error instanceof DOMException && error.name === "AbortError")) {
				this.#requestFailed(error);
			}
			this.#sync();
		}
	}

	#played(track: Track) {
		this.#playedStream = true;
		if (preferences.values.saveRecents && !preferences.privateSession) {
			recents.add(track, this.index >= 0 ? this.#queue.playlist : null);
		}
	}

	send(action: { action: "toggle" | "seek" | "volume"; value?: number }) {
		const audio = this.#audio;
		if (!audio || !this.#track) return;
		if (action.action === "toggle") {
			if (this.#waiting) {
				this.#automaticAttempts = 0;
				if (this.autoResume) {
					this.#waiting = "paused";
					this.error = null;
				} else if (Date.now() < this.#retryAt && !this.#estimated) {
					this.#waiting = "auto";
				} else void this.#playCurrent();
				return;
			}
			this.#stopFade();
			if (this.#resolving) {
				this.#request++;
				this.#resolving = false;
				this.#failed = true;
				this.#sync();
			} else if (this.#parked || this.#failed || audio.error) {
				if (!this.#blocked(this.#track)) void this.#playCurrent();
			} else if (audio.paused || audio.ended) {
				this.#pausedByUser = false;
				if (this.#missedKey) {
					this.#parked = true;
					void this.#playCurrent();
					return;
				}
				void audio.play().catch((error: unknown) => (this.error = errorText(error)));
			} else {
				this.#pausedByUser = true;
				audio.pause();
			}
		} else if (action.action === "seek" && action.value !== undefined) {
			if (this.#parked || this.#waiting || this.#restoreSeek) {
				this.positionMs = Math.max(0, action.value);
				this.#publish(false);
			} else {
				audio.currentTime = Math.max(0, action.value / 1000);
				this.positionMs = Math.max(0, Math.round(action.value));
			}
			if (this.readyToTry) this.#interruptedSong = { uri: this.#track.uri, positionMs: this.positionMs };
			this.#save(true);
		} else if (action.action === "volume" && action.value !== undefined) {
			this.#volume = Math.max(0, Math.min(100, action.value));
			try { localStorage.setItem("ssc:volume", String(this.#volume)); } catch { /* Session only. */ }
			this.applyAudioSettings();
			this.#sync();
		}
	}

	#sync = () => {
		if (this.#resolving) return;
		if (this.#parked) {
			this.#publish(false);
			return;
		}
		if (!this.#failed && !this.#restoreSeek) this.positionMs = Math.round((this.#audio?.currentTime ?? 0) * 1000);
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
			const next = this.adjacent(1);
			if (preferences.values.crossfade && preferences.values.autoAdvance && !this.#outgoing
				&& remaining > 0 && remaining <= 3 && audio.duration > 6
				&& isLocal(next?.uri) && next?.uri !== this.#track?.uri) {
				this.#queue = this.#queue.at(this.#queue.adjacent(1, this.repeat));
				void this.#playCurrent(1, this.#queue.items.length - 1, remaining);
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
		this.#save(!playing);
	}

	#resetSessions() {
		this.#playedStream = false;
		this.#restoreSeek = false;
		this.#source = ++this.#sources;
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
		if (this.#resolving || (this.sessionInterrupted && this.#parked)) return;
		const code = this.#audio?.error?.code;
		if (code && episode(this.#track?.uri)) {
			this.#fail("The publisher’s audio couldn’t play. Open the episode in Spotify instead.");
		} else if (code === 3 && this.#sessions.size && !this.positionMs) {
			this.#fail("WebKit could not decode the protected audio during FairPlay startup (media error 3).");
		} else if (code) {
			this.#fail(`Audio playback failed (media error ${code}).`);
		}
	};

	// A parked queue, a speculative lookup or a canceled selection cannot
	// start protected playback. Ignore stale events during any cooldown.
	#inactive(audio: WebKitAudio) {
		return !this.#track || this.sessionInterrupted || this.#parked || this.#failed || this.#resolving ||
			audio !== this.#audio || this.#waiting !== null || this.#pausedByUser ||
			(!this.#estimated && Date.now() < this.#retryAt);
	}

	#skipKey(audio: WebKitAudio) {
		if (!this.#inactive(audio)) return false;
		if (audio === this.#audio && this.#pausedByUser) this.#missedKey = true;
		return true;
	}

	async #onNeedKey(audio: WebKitAudio, event: WebKitNeedKeyEvent) {
		if (episode(this.#track?.uri) || this.#skipKey(audio)) return;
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
				if (source !== this.#source || this.#skipKey(audio)) return;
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
					if (this.#estimated) {
						this.#estimated = false;
						this.#retryAt = 0;
						this.#interruptedSong = undefined;
					}
				} catch (error) {
					this.#rememberLimit(error);
					if (source !== this.#source) return;
					this.#requestFailed(error, "FairPlay license failed — ");
				} finally {
					pending.delete(challenge);
				}
			});
			session.addEventListener("webkitkeyerror", () => {
				if (source === this.#source) this.#fail("WebKit could not use the FairPlay key for this track.");
			});
		} catch (error) {
			if (source === this.#source) this.#requestFailed(error);
		}
	}
}

export const player = new Player();
