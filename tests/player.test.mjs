import { expect, test } from "bun:test";

function needKey(audio) {
	const uri = Buffer.from("skd://ab", "utf16le");
	const initData = Buffer.alloc(4 + uri.length);
	initData.writeUInt32LE(uri.length);
	uri.copy(initData, 4);
	audio.dispatchEvent(Object.assign(new Event("webkitneedkey"), { initData }));
}

async function withPlayer(run) {
	let audio, session, attempts = 0;
	const ramps = [];
	const node = () => ({
		connect(next) { return next; }, threshold: {}, ratio: {}, knee: {}, frequency: {},
		gain: { cancelScheduledValues() {}, setValueAtTime() {}, linearRampToValueAtTime(v) { ramps.push(v); } },
	});
	class AudioContext {
		createGain = node;
		createBiquadFilter = node;
		createDynamicsCompressor = node;
		createMediaElementSource = node;
		close() {}
		resume() {}
	}
	const counts = { ramps, sessions: 0, certificates: 0, licenses: 0, loads: 0, qualities: [], audio: () => audio };
	class AudioStub extends EventTarget {
		constructor() { super(); audio = this; }
		paused = true;
		readyState = 0;
		load() { counts.loads++; this.error = null; this.ended = false; }
		removeAttribute(name) { if (name === "src") this.src = ""; }
		webkitSetMediaKeys(keys) { this.webkitKeys = keys; }
		pause() { this.paused = true; this.dispatchEvent(new Event("pause")); }
		async play() { this.ended = false; this.paused = false; this.dispatchEvent(new Event("play")); }
	}
	class Keys {
		createSession() {
			counts.sessions++;
			session = new EventTarget();
			const current = session;
			current.close = () => { current.closed = (current.closed ?? 0) + 1; };
			return session;
		}
	}
	const { setTimeout } = globalThis;
	const previous = new Map(["setTimeout", "window", "$state", "Audio", "AudioContext", "HTMLMediaElement"].map(k => [k, globalThis[k]]));
	Object.assign(globalThis, {
		$state: value => value,
		// Skips wait half a second. Run that wait at once so the tests stay quick.
		setTimeout: (done, ms, ...args) => {
			if (ms === 500) counts.pauses = (counts.pauses ?? 0) + 1;
			return setTimeout(done, ms === 500 ? 0 : ms, ...args);
		},
		Audio: AudioStub,
		AudioContext,
		HTMLMediaElement: { HAVE_FUTURE_DATA: 3 },
		window: {
			addEventListener(name, fn) { if (name === "pagehide") counts.quit = fn; },
			removeEventListener() {},
			setInterval(callback) { counts.tick = callback; return 1; },
			clearInterval() { delete counts.tick; },
			WebKitMediaKeys: Keys,
			__TAURI_INTERNALS__: {
				async invoke(command, args) {
					switch (command) {
						case "auth_status": return true;
						case "now_playing": return null;
						case "search":
							return [{ uri: "seed", artist: "Artist" }, { uri: "new", artist: "Artist" }];
						case "resolve_episode":
							counts.episode = args;
							return counts.resolvePodcast?.() ?? "http://127.0.0.1:1234/test/episode";
						case "resolve_media":
							counts.qualities.push(args.quality);
							attempts++;
							if (args.uri === "limited") throw { kind: "playback_limited", message: { seconds: 90, estimated: false } };
							if (args.uri === "missing") throw { kind: "track_unavailable", message: "Unavailable" };
							if (args.uri === "offline") throw { kind: "network", message: "Offline" };
							return { playlistUrl: "mock.m3u8" };
						case "fairplay_certificate": counts.certificates++; return [1];
						case "fairplay_license": counts.licenses++; throw { kind: "network", message: "Mock HTTP 403" };
						default: throw Error(command);
					}
				},
			},
		},
	});
	let cleanup;
	try {
		const { player } = await import("../src/lib/player.svelte.ts");
		cleanup = player.start();
		await run(player, audio, () => session, () => attempts, counts);
	} finally {
		cleanup?.();
		for (const [key, value] of previous) {
			if (value === undefined) delete globalThis[key];
			else globalThis[key] = value;
		}
	}
}

test("duplicate player events share a license request and a failed license allows a fresh retry", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await player.play({ uri: "mock" });
		expect(player.buffering).toBe(true);
		expect(player.now.playing).toBe(false);
		for (let i = 0; i < 2; i++) needKey(audio);
		await Bun.sleep(0);
		expect(counts.sessions).toBe(1);
		for (let i = 0; i < 2; i++) {
			session().dispatchEvent(Object.assign(new Event("webkitkeymessage"), { message: new Uint8Array([1]) }));
		}
		await Bun.sleep(0);
		expect(counts.licenses).toBe(1);
		expect(audio.paused).toBe(true);
		expect(player.buffering).toBe(false);
		audio.error = { code: 3 };
		audio.dispatchEvent(new Event("error"));
		expect(player.error).toContain("Mock HTTP 403");
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		expect(attempts()).toBe(2);
		needKey(audio);
		await Bun.sleep(0);
		expect(counts.sessions).toBe(2);
		audio.readyState = 4;
		audio.dispatchEvent(new Event("playing"));
		expect(player.now.playing).toBe(true);
		expect(player.error).toBeNull();
	}));

test("a license 429 resumes once at the interrupted position and keeps the queue", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const original = Date.now;
		let now = original();
		const ipc = window.__TAURI_INTERNALS__;
		const invoke = ipc.invoke;
		let licenses = 0;
		ipc.invoke = async (command, args) => {
			if (command !== "fairplay_license") return invoke(command, args);
			licenses++;
			throw { kind: "playback_limited", message: { seconds: 60, estimated: false } };
		};
		try {
			Date.now = () => now;
			await player.playList("original", [{ uri: "first" }, { uri: "test-stream" }], 1);
			audio.readyState = 4;
			audio.duration = 180;
			audio.currentTime = 37.625;
			audio.dispatchEvent(new Event("playing"));
			needKey(audio);
			await Bun.sleep(0);
			const event = () => Object.assign(new Event("webkitkeymessage"), { message: new Uint8Array([1]) });
			session().dispatchEvent(event());
			await Bun.sleep(0);
			expect(player.retrySeconds).toBe(60);
			expect(player.autoResume).toBe(true);
			expect(audio.paused).toBe(true);
			expect(player.error.match(/429/g)).toHaveLength(1);
			session().dispatchEvent(event());
			expect(licenses).toBe(1);
			expect(attempts()).toBe(1);
			now += 5_000;
			counts.tick();
			await Bun.sleep(0);
			expect(player.retrySeconds).toBe(55);
			expect(player.positionMs).toBe(37625);
			expect(attempts()).toBe(1);
			audio.currentTime = 0;
			now += 55_000;
			counts.tick();
			counts.tick();
			await Bun.sleep(0);
			expect(player.retrySeconds).toBe(0);
			expect(player.autoResume).toBe(false);
			expect(player.positionMs).toBe(37625);
			audio.dispatchEvent(new Event("loadedmetadata"));
			expect(audio.currentTime).toBe(37.625);
			expect(player.playlistUri).toBe("original");
			expect(player.index).toBe(1);
			expect(audio.paused).toBe(false);
			counts.tick();
			await Bun.sleep(0);
			expect(attempts()).toBe(2);
			expect(player.error).toBeNull();
		} finally {
			Date.now = original;
		}
	}));

test("playlist selection, next, previous, automatic advance, repeat and shuffle", () =>
	withPlayer(async (player, audio) => {
		const tracks = ["A", "B", "A"].map(uri => ({ uri }));
		await player.playList("mix", tracks, 1);
		expect(player.now.track.uri).toBe("B");
		await player.step(-1);
		expect(player.canPrevious).toBe(false);
		await player.step(1);
		audio.ended = true;
		audio.dispatchEvent(new Event("ended"));
		await Bun.sleep(0);
		expect(player.index).toBe(2);
		expect(player.canNext).toBe(false);
		expect(player.now.track.uri).toBe("A");
		player.toggleRepeat();
		await player.step(1);
		expect(player.index).toBe(0);
		player.toggleShuffle();
		const seen = new Set([player.index]);
		for (let i = 1; i < tracks.length; i++) {
			await player.step(1);
			seen.add(player.index);
		}
		expect(seen.size).toBe(3);
		await player.play({ uri: "single" });
		expect(player.canNext).toBe(false);
		expect(player.playlistUri).toBe("");
	}));

test("playlist skips unavailable tracks in either direction but respects explicit selections and network errors", () =>
	withPlayer(async (player) => {
		const tracks = ["A", "missing", "B", "offline", "C"].map(uri => ({ uri }));
		await player.playList("mix", tracks);
		await player.step(1);
		expect(player.index).toBe(2);
		await player.step(-1);
		expect(player.index).toBe(0);
		await player.playList("mix", tracks, 1);
		expect(player.index).toBe(1);
		expect(player.error).toBe("Unavailable");
		await player.step(1);
		await player.step(1);
		expect(player.index).toBe(3);
		expect(player.error).toBe("Offline");
	}));

test("pausing a cooldown cancels automatic playback until Play is pressed", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const original = Date.now;
		const now = new Date(2026, 11, 25, 16, 0, 0).getTime();
		try {
			Date.now = () => now;
			await player.playList("mix", [{ uri: "limited" }, { uri: "B" }]);
			expect(player.error).toContain("429");
			expect(player.error).toContain(new Date(now + 90_000).toLocaleTimeString());
			expect(player.retrySeconds).toBe(90);
			player.send({ action: "toggle" });
			expect(player.autoResume).toBe(false);
			player.prepare({ uri: "C" });
			await player.play({ uri: "C" });
			await player.step(1);
			expect(attempts()).toBe(1);
			expect(player.index).toBe(0);
			expect(player.buffering).toBe(false);
			expect(audio.paused).toBe(true);
			Date.now = () => now + 90_000;
			counts.tick();
			await Bun.sleep(0);
			expect(attempts()).toBe(1);
			expect(audio.paused).toBe(true);
			await player.step(1);
			expect(attempts()).toBe(2);
			expect(player.index).toBe(1);
			expect(player.retrySeconds).toBe(0);
		} finally {
			Date.now = original;
		}
	}));

test("a new selection replaces a pending resume without an early request", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const original = Date.now;
		try {
			await player.playList("mix", [{ uri: "limited" }, { uri: "replacement" }]);
			player.send({ action: "seek", value: 8000 });
			await player.step(1);
			expect(player.positionMs).toBe(0);
			expect(player.now.track.uri).toBe("replacement");
			expect(attempts()).toBe(1);
			Date.now = () => original() + 91_000;
			counts.tick();
			await Bun.sleep(0);
			expect(player.index).toBe(1);
			expect(attempts()).toBe(2);
			expect(audio.paused).toBe(false);
		} finally { Date.now = original; }
	}));

test("consecutive 429s wait each time and stop after three automatic attempts", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const original = Date.now;
		let now = original();
		try {
			Date.now = () => now;
			await player.play({ uri: "limited" });
			for (let i = 1; i <= 3; i++) {
				expect(player.autoResume).toBe(true);
				now += 89_000;
				counts.tick();
				await Bun.sleep(0);
				expect(attempts()).toBe(i);
				now += 1000;
				counts.tick();
				await Bun.sleep(0);
				expect(attempts()).toBe(i + 1);
			}
			expect(player.autoResume).toBe(false);
			now += 90_000;
			counts.tick();
			await Bun.sleep(0);
			expect(attempts()).toBe(4);
			expect(audio.paused).toBe(true);
		} finally { Date.now = original; }
	}));

test("skipping quickly loads only the song the user stops on", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await player.playList("mix", ["A", "B", "C", "D", "E"].map((uri) => ({ uri })));
		expect(attempts()).toBe(1);
		expect(counts.pauses).toBeUndefined();
		const skips = [player.step(1), player.step(1), player.step(1)];
		expect(player.now.track.uri).toBe("D");
		expect(player.buffering).toBe(true);
		// B loads at once. C is passed over, and D waits for the skipping to stop.
		expect(attempts()).toBe(2);
		await Promise.all(skips);
		expect(attempts()).toBe(3);
		expect(player.index).toBe(3);
		expect(audio.paused).toBe(false);
	}));

// Pretend the current song has its license and has been playing.
async function listenTo(counts, session) {
	const audio = counts.audio();
	needKey(audio);
	await Bun.sleep(0);
	audio.readyState = 4;
	audio.duration = 180;
	audio.currentTime = 40;
	audio.dispatchEvent(new Event("playing"));
	return { audio, session: session() };
}

async function playThrough(counts, session, answer) {
	const song = await listenTo(counts, session);
	await answer();
	return song;
}

test("A, B, A reuses the same two streams, including when the queue goes back again", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const answer = unlock(counts, session);
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		const a = await playThrough(counts, session, answer);
		await player.step(1);
		const b = await playThrough(counts, session, answer);
		expect(a.audio.paused).toBe(true);
		player.prepare({ uri: "A" });
		await player.step(-1);
		expect(a.audio.paused).toBe(false);
		expect(a.audio.currentTime).toBe(0);
		expect(b.audio.paused).toBe(true);
		b.audio.ended = true;
		b.audio.dispatchEvent(new Event("ended"));
		expect(player.index).toBe(0);
		b.audio.ended = false;
		await player.step(1);
		expect(b.audio.paused).toBe(false);
		expect(counts.licenses).toBe(2);
		expect(counts.sessions).toBe(2);
		expect(attempts()).toBe(2);
	}));

for (const action of ["quit", "sign out"]) test("the sixth song evicts the oldest and " + action + " releases the rest", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const answer = unlock(counts, session);
		const songs = [];
		for (let i = 0; i < 6; i++) {
			await player.play({ uri: "S" + i });
			songs.push(await playThrough(counts, session, answer));
			expect(songs.filter(s => !s.session.closed)).toHaveLength(Math.min(i + 1, 5));
		}
		expect(songs[0].session.closed).toBe(1);
		expect(songs[0].audio.src).toBe("");
		await player.play({ uri: "S1" });
		expect(songs[1].audio.paused).toBe(false);
		expect(counts.licenses).toBe(6);
		if (action === "quit") counts.quit();
		else player.signedOut();
		for (const song of songs) {
			expect(song.session.closed).toBe(1);
			expect(song.audio.src).toBe("");
		}
	}));

test("returning to a song makes it the most recent and stale elements are discarded", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const answer = unlock(counts, session);
		const songs = [];
		for (const uri of ["A", "B", "C", "D", "E"]) {
			await player.play({ uri });
			songs.push(await playThrough(counts, session, answer));
		}
		await player.play({ uri: "A" });
		await player.play({ uri: "F" });
		expect(songs[1].session.closed).toBe(1);
		expect(songs[0].session.closed).toBeUndefined();
		songs[0].audio.error = { code: 3 };
		await player.play({ uri: "A" });
		expect(songs[0].session.closed).toBe(1);
		expect(player.error).toBeNull();
	}));

test("one song on repeat loops on the same element with just one unlock", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const answer = unlock(counts, session);
		await player.play({ uri: "loop" });
		const first = await playThrough(counts, session, answer);
		const loads = counts.loads;
		player.toggleRepeat();
		for (let i = 0; i < 25; i++) {
			Object.assign(audio, { ended: true, paused: true, currentTime: audio.duration });
			audio.dispatchEvent(new Event("ended"));
			await Bun.sleep(0);
			expect(audio.currentTime).toBe(0);
			expect(player.now.playing).toBe(true);
			expect(player.positionMs).toBe(0);
		}
		expect(first.session.closed).toBeUndefined();
		expect(counts.loads).toBe(loads);
		expect(counts.sessions).toBe(1);
		expect(counts.licenses).toBe(1);
		expect(attempts()).toBe(1);
		player.toggleRepeat();
		Object.assign(audio, { ended: true, paused: true, currentTime: audio.duration });
		audio.dispatchEvent(new Event("ended"));
		expect(player.now.playing).toBe(false);
	}));

test("the queue comes back paused after a restart, for the same account only", async () => {
	const saved = new Map();
	const storage = globalThis.localStorage;
	globalThis.localStorage = {
		getItem: (key) => saved.get(key) ?? null,
		setItem: (key, value) => saved.set(key, String(value)),
		removeItem: (key) => saved.delete(key),
	};
	const song = (id) => ({
		uri: `spotify:track:${id}`, title: id, artist: "Someone", album: "Album", durationMs: 180_000, artwork: null,
		artists: [{ uri: "spotify:artist:main", name: "Someone", extra: "not saved" }, { uri: "https://example.com", name: "invalid" }],
		albumUri: "spotify:album:record",
	});
	try {
		await withPlayer(async (player, audio) => {
			await Bun.sleep(0);
			player.connectAccount("me");
			await player.playList("spotify:album:record", [song("one"), song("two")], 1);
			audio.readyState = 4;
			audio.currentTime = 42;
			audio.dispatchEvent(new Event("timeupdate"));
		});
		await withPlayer(async (player) => {
			await Bun.sleep(0);
			player.connectAccount("someone else");
			expect(player.now).toBeNull();
		});
		await withPlayer(async (player, audio, session, attempts) => {
			await Bun.sleep(0);
			player.connectAccount("me");
			expect(player.now.track.title).toBe("two");
			expect(player.playlistUri).toBe("spotify:album:record");
			expect(player.now.track.albumUri).toBe("spotify:album:record");
			expect(player.now.track.artists).toEqual([{ uri: "spotify:artist:main", name: "Someone" }]);
			expect(player.positionMs).toBe(42_000);
			expect(player.now.playing).toBe(false);
			expect(attempts()).toBe(0);
			player.updateHistorySettings();
			expect(saved.has("ssc:queue:v1")).toBe(true);
		});
	} finally {
		globalThis.localStorage = storage;
	}
});

test("gives the exact place in the song for lyrics", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		expect(player.playheadMs()).toBeNull();
		await player.playList("mix", [{ uri: "A" }]);
		const { audio: playing } = await listenTo(counts, session);
		playing.readyState = 4;
		playing.currentTime = 12.345;
		// No event has fired since, so positionMs is behind.
		expect(player.playheadMs()).toBeCloseTo(12_345);
		playing.seeking = true;
		expect(player.playheadMs()).toBeNull();
	}));

test("a single skip loads without a pause", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		await player.step(1);
		expect(attempts()).toBe(2);
		expect(counts.pauses).toBeUndefined();
		expect(audio.paused).toBe(false);
	}));

test("only a song the mouse rests on is looked up early", () =>
	withPlayer(async (player, audio, session, attempts) => {
		const { prepareTrack } = await import("../src/lib/actions.ts");
		const point = (type) => Object.assign(new Event(type), { pointerType: "mouse" });
		const [passed, rested] = [new EventTarget(), new EventTarget()];
		const stop = [prepareTrack({ uri: "P" })(passed), prepareTrack({ uri: "R" })(rested)];
		passed.dispatchEvent(point("pointerenter"));
		passed.dispatchEvent(point("pointerleave"));
		rested.dispatchEvent(point("pointerenter"));
		expect(attempts()).toBe(0);
		await Bun.sleep(200);
		expect(attempts()).toBe(1);
		await player.play({ uri: "R" });
		expect(attempts()).toBe(1);
		stop.forEach((end) => end());
	}));

test("pausing during quick skips never loads the song", () =>
	withPlayer(async (player, audio, session, attempts) => {
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }, { uri: "C" }]);
		await player.step(1);
		const skip = player.step(1);
		player.send({ action: "toggle" });
		await skip;
		expect(attempts()).toBe(2);
		expect(player.now.track.uri).toBe("C");
		expect(player.now.playing).toBe(false);
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		expect(attempts()).toBe(3);
	}));

test("a song ending moves on without the skip pause", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		audio.ended = true;
		audio.dispatchEvent(new Event("ended"));
		await Bun.sleep(0);
		expect(player.index).toBe(1);
		expect(attempts()).toBe(2);
		expect(counts.pauses).toBeUndefined();
	}));

test("a 429 only gives a time when Spotify did", async () => {
	const { errorText } = await import("../src/lib/api.ts");
	const text = (estimated) => errorText({ kind: "playback_limited", message: { seconds: 900, estimated } });
	expect(text(true)).toContain("didn’t say how long to wait. Press Play");
	expect(text(true)).not.toMatch(/minute|second/);
	expect(text(false)).toContain("asked Marble to wait until");
});

test("without a wait from Spotify, only the user tries again", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const original = Date.now;
		const ipc = window.__TAURI_INTERNALS__;
		const invoke = ipc.invoke;
		let refuse = true;
		ipc.invoke = async (command, args) => {
			const answer = await invoke(command, args);
			if (command === "resolve_media" && refuse) {
				throw { kind: "playback_limited", message: { seconds: 30, estimated: true } };
			}
			return answer;
		};
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		expect(player.autoResume).toBe(false);
		expect(player.retrySeconds).toBe(0);
		expect(player.error).toContain("429");
		// Nothing is asked for until the user does, however long that takes.
		try {
			Date.now = () => original() + 3_600_000;
			counts.tick();
			await Bun.sleep(0);
		} finally { Date.now = original; }
		expect(attempts()).toBe(1);
		player.send({ action: "seek", value: 8000 });
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		expect(attempts()).toBe(2);
		expect(player.positionMs).toBe(8000);
		// Selecting a different song waits for another explicit Play.
		await player.step(1);
		expect(attempts()).toBe(2);
		expect(player.readyToTry).toBe(true);
		expect(player.now.track.uri).toBe("B");
		refuse = false;
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		expect(attempts()).toBe(3);
		expect(player.error).toBeNull();
	}));

function refuseUnlock(counts, session, estimated = true) {
	const answer = unlock(counts, session);
	const ipc = window.__TAURI_INTERNALS__;
	const invoke = ipc.invoke;
	let refused = true;
	ipc.invoke = async (command, args) => {
		const result = await invoke(command, args);
		if (command === "fairplay_license" && refused) {
			throw { kind: "playback_limited", message: { seconds: 30, estimated } };
		}
		return result;
	};
	return { answer, refuse(value) { refused = value; } };
}

test("five Next presses after a 429 select silently, then Play tries exactly once", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const gate = refuseUnlock(counts, session);
		const tracks = Array.from({ length: 7 }, (_, i) => ({ uri: "T" + i }));
		await player.playList("mix", tracks);
		await playThrough(counts, session, gate.answer);
		expect(player.readyToTry).toBe(true);
		for (let i = 1; i <= 5; i++) {
			await player.skip();
			expect(player.index).toBe(i);
			expect(player.parked).toBe(true);
			expect(player.now.playing).toBe(false);
			expect(player.buffering).toBe(false);
			needKey(counts.audio());
		}
		await Bun.sleep(0);
		expect(counts.licenses).toBe(1);
		expect(attempts()).toBe(1);
		expect(counts.sessions).toBe(1);
		gate.refuse(false);
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		await playThrough(counts, session, gate.answer);
		expect(counts.licenses).toBe(2);
		expect(attempts()).toBe(2);
		expect(player.now.track.uri).toBe("T5");
		expect(player.readyToTry).toBe(false);
		await player.skip();
		expect(attempts()).toBe(3);
	}));

test("Previous and auto-advance keep a refused song ready at its saved position", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const gate = refuseUnlock(counts, session);
		gate.refuse(false);
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }, { uri: "C" }]);
		const a = await playThrough(counts, session, gate.answer);
		await player.skip();
		gate.refuse(true);
		await playThrough(counts, session, gate.answer);
		expect(player.positionMs).toBe(40_000);
		player.send({ action: "seek", value: 42_345 });
		await player.step(1);
		expect(player.positionMs).toBe(0);
		await player.step(-1);
		expect(player.positionMs).toBe(42_345);
		await player.step(-1);
		expect(player.now.track.uri).toBe("A");
		expect(a.audio.paused).toBe(false);
		expect(player.readyToTry).toBe(false);
		Object.assign(a.audio, { paused: true, ended: true, currentTime: a.audio.duration });
		a.audio.dispatchEvent(new Event("ended"));
		await Bun.sleep(0);
		expect(player.now.track.uri).toBe("B");
		expect(player.positionMs).toBe(42_345);
		expect(player.readyToTry).toBe(true);
		expect(attempts()).toBe(2);
		expect(counts.licenses).toBe(2);
		gate.refuse(false);
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		counts.audio().dispatchEvent(new Event("loadedmetadata"));
		expect(counts.audio().currentTime).toBe(42.345);
	}));

test("a retained song plays immediately during a server wait without a request", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const answer = unlock(counts, session);
		await player.playList("mix", [{ uri: "A" }, { uri: "limited" }]);
		const a = await playThrough(counts, session, answer);
		await player.skip();
		expect(player.autoResume).toBe(true);
		await player.step(-1);
		expect(a.audio.paused).toBe(false);
		expect(player.now.playing).toBe(true);
		expect(player.autoResume).toBe(false);
		expect(counts.licenses).toBe(1);
		expect(attempts()).toBe(2);
	}));

test("a wait that Spotify gave is still kept", () =>
	withPlayer(async (player, audio, session, attempts) => {
		await player.play({ uri: "limited" });
		expect(player.autoResume).toBe(true);
		expect(player.retrySeconds).toBeGreaterThan(0);
		await player.play({ uri: "limited" });
		expect(attempts()).toBe(1);
	}));

test("an idle or parked selection never asks for a certificate or license", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await Bun.sleep(0);
		needKey(audio);
		player.enqueue({ uri: "queued" });
		needKey(audio);
		player.prepare({ uri: "hovered" });
		await Bun.sleep(0);
		expect(player.parked).toBe(true);
		expect(counts.certificates).toBe(0);
		expect(counts.sessions).toBe(0);
		expect(counts.licenses).toBe(0);
		expect(audio.paused).toBe(true);
	}));

test("signing out cancels a pending resume", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const original = Date.now;
		try {
			await player.play({ uri: "limited" });
			expect(player.autoResume).toBe(true);
			player.signedOut();
			Date.now = () => original() + 91_000;
			counts.tick();
			await Bun.sleep(0);
			expect(player.autoResume).toBe(false);
			expect(attempts()).toBe(1);
			expect(audio.paused).toBe(true);
		} finally { Date.now = original; }
	}));

test("a 429 during preparation leaves the loaded song and queue intact", () =>
	withPlayer(async (player, audio, session, attempts) => {
		await player.playList("mix", [{ uri: "loaded" }, { uri: "limited" }]);
		audio.readyState = 4;
		audio.duration = 120;
		audio.currentTime = 5;
		audio.dispatchEvent(new Event("playing"));
		expect(attempts()).toBe(1);
		player.prepare({ uri: "limited" });
		await Bun.sleep(0);
		await player.step(1);
		expect(attempts()).toBe(2);
		expect(player.index).toBe(0);
		expect(player.now.playing).toBe(true);
		expect(player.retrySeconds).toBe(0);
		player.send({ action: "toggle" });
		expect(audio.paused).toBe(true);
		player.send({ action: "toggle" });
		expect(audio.paused).toBe(false);
	}));

test("repeat stops after one pass over an unavailable playlist", () =>
	withPlayer(async (player, audio, session, attempts) => {
		const tracks = [{ uri: "missing" }, { uri: "missing" }];
		await player.playList("mix", tracks);
		expect(attempts()).toBe(2);
		player.toggleRepeat();
		await player.step(1);
		expect(attempts()).toBe(4);
		expect(player.error).toBe("Unavailable");
	}));

test("preparing a selection shares the pending lookup and never starts playback itself", () =>
	withPlayer(async (player, audio, session, attempts) => {
		await Bun.sleep(0);
		const track = { uri: "A" };
		player.prepare(track);
		player.prepare(track);
		expect(attempts()).toBe(1);
		expect(audio.paused).toBe(true);
		expect(audio.src).toBeUndefined();
		await player.play(track);
		expect(attempts()).toBe(1);
		expect(audio.paused).toBe(false);
	}));

test("selecting the same track twice does not reload the player", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const track = { uri: "same" };
		await Promise.all([player.play(track), player.play(track)]);
		audio.readyState = 4;
		audio.currentTime = 20;
		await player.play(track);
		expect(audio.currentTime).toBe(0);
		expect(counts.loads).toBe(0);
		expect(attempts()).toBe(1);
	}));

test("browsing and focusing rows make no media requests, pressing and playing share one lookup", () =>
	withPlayer(async (player, audio, session, attempts) => {
		const { prepareTrack } = await import("../src/lib/actions.ts");
		const node = new EventTarget();
		const track = { uri: "pressed" };
		const detach = prepareTrack(track)(node);
		node.dispatchEvent(new Event("pointerenter"));
		node.dispatchEvent(new Event("focus"));
		node.dispatchEvent(Object.assign(new Event("pointerdown"), { button: 2, isPrimary: true }));
		await Bun.sleep(120);
		expect(attempts()).toBe(0);
		node.dispatchEvent(Object.assign(new Event("pointerdown"), { button: 0, isPrimary: true }));
		expect(attempts()).toBe(1);
		await player.play(track);
		expect(attempts()).toBe(1);
		detach();
	}));

test("only preload the upcoming song in the final five seconds and share it with Next", () =>
	withPlayer(async (player, audio, session, attempts) => {
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		audio.duration = 120;
		audio.readyState = 4;
		audio.currentTime = 0;
		audio.dispatchEvent(new Event("playing"));
		expect(attempts()).toBe(1);
		audio.currentTime = 115;
		audio.dispatchEvent(new Event("timeupdate"));
		audio.dispatchEvent(new Event("timeupdate"));
		expect(attempts()).toBe(2);
		expect(player.now.track.uri).toBe("A");
		await player.step(1);
		expect(attempts()).toBe(2);
		expect(player.now.track.uri).toBe("B");
		await player.step(-1);
		expect(attempts()).toBe(2);
		expect(player.now.track.uri).toBe("A");
	}));

test("a speculative lookup failure does not block a new request", () =>
	withPlayer(async (player, audio, session, attempts) => {
		await Bun.sleep(0);
		player.prepare({ uri: "offline" });
		await Bun.sleep(0);
		expect(attempts()).toBe(1);
		await player.play({ uri: "offline" });
		expect(attempts()).toBe(2);
		expect(player.error).toBe("Offline");
	}));

test("refreshes an evicted next track near the end without repeated lookups", () =>
	withPlayer(async (player, audio, session, attempts) => {
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		audio.readyState = 4;
		audio.duration = 150;
		audio.currentTime = 1;
		audio.dispatchEvent(new Event("playing"));
		for (const uri of ["B", "C", "D", "E", "F"]) player.prepare({ uri });
		expect(attempts()).toBe(6);
		audio.currentTime = 146;
		audio.dispatchEvent(new Event("timeupdate"));
		audio.dispatchEvent(new Event("timeupdate"));
		expect(attempts()).toBe(7);
		await player.step(1);
		expect(attempts()).toBe(7);
		expect(player.now.track.uri).toBe("B");
	}));

test("Marble playback switches disable preparation, history and automatic advance", () =>
	withPlayer(async (player, audio, session, attempts) => {
		const { preferences } = await import("../src/lib/preferences.svelte.ts");
		const { recents } = await import("../src/lib/recents.svelte.ts");
		const before = { ...preferences.values };
		const old = recents.items;
		try {
			Object.assign(preferences.values, { preload: false, autoAdvance: false, saveRecents: false });
			await player.playList("playlist", [{ uri: "First" }, { uri: "Second" }]);
			player.prepare({ uri: "Second" });
			audio.ended = true;
			audio.dispatchEvent(new Event("ended"));
			await Bun.sleep(0);
			expect(player.index).toBe(0);
			expect(attempts()).toBe(1);
			expect(recents.items).toBe(old);
			player.signedOut();
			expect(player.now).toBeNull();
			expect(player.canNext).toBe(false);
		} finally {
			Object.assign(preferences.values, before);
		}
	}));

test("volume applies immediately and stale prepared quality is ignored after a change or stall", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const { preferences } = await import("../src/lib/preferences.svelte.ts");
		const before = { ...preferences.values };
		try {
			await Bun.sleep(0);
			player.prepare({ uri: "prepare" });
			preferences.values.quality = "High";
			await player.play({ uri: "prepare" });
			preferences.values.level = "Quiet";
			player.applyAudioSettings();
			expect(audio.volume).toBeCloseTo(0.3);
			audio.currentTime = 10;
			audio.dispatchEvent(new Event("timeupdate"));
			audio.dispatchEvent(new Event("stalled"));
			await player.play({ uri: "after-stall" });
			preferences.values.autoQuality = false;
			await player.play({ uri: "manual" });
			expect(counts.qualities).toEqual(["Automatic", "High", "Low", "High"]);
		} finally {
			Object.assign(preferences.values, before);
		}
	}));

test("autoplay continues with the same artist and a private session leaves no local history", () =>
	withPlayer(async (player, audio) => {
		const { preferences } = await import("../src/lib/preferences.svelte.ts");
		const { recents } = await import("../src/lib/recents.svelte.ts");
		const before = recents.items;
		preferences.privateSession = true;
		preferences.values.autoplay = true;
		try {
			await player.play({ uri: "seed", artist: "Artist" });
			audio.ended = true;
			audio.dispatchEvent(new Event("ended"));
			await Bun.sleep(0);
			expect(player.now.track.uri).toBe("new");
			expect(recents.items).toBe(before);
			player.signedOut();
			expect(preferences.privateSession).toBe(false);
		} finally {
			preferences.values.autoplay = false;
			preferences.privateSession = false;
		}
	}));

test("with autoplay on, Next works on a single song but Back doesn't", () =>
	withPlayer(async (player, audio, session, attempts) => {
		const { preferences } = await import("../src/lib/preferences.svelte.ts");
		const ipc = window.__TAURI_INTERNALS__;
		const invoke = ipc.invoke;
		let searches = 0;
		ipc.invoke = (command, args) => {
			if (command === "search") searches++;
			return invoke(command, args);
		};
		try {
			await player.play({ uri: "seed", artist: "Artist" });
			expect([player.canSkip, player.canPrevious]).toEqual([false, false]);
			await player.skip();
			expect(player.now.track.uri).toBe("seed");
			preferences.values.autoplay = true;
			expect([player.canSkip, player.canPrevious]).toEqual([true, false]);
			// On repeat, a single song has nowhere to go. It still loops when it ends.
			player.toggleRepeat();
			expect([player.canSkip, player.canGoBack, player.canNext]).toEqual([false, false, true]);
			await player.skip();
			expect([player.now.track.uri, searches]).toEqual(["seed", 0]);
			player.toggleRepeat();
			expect(player.canSkip).toBe(true);
			// Pressing it twice only looks once, and starts one song.
			const loaded = attempts();
			await Promise.all([player.skip(), player.skip()]);
			await Bun.sleep(0);
			expect(player.now.track.uri).toBe("new");
			expect([searches, attempts() - loaded]).toEqual([1, 1]);
			expect(player.canGoBack).toBe(true);
			// Nothing else by them is left, so it says so and the song plays on.
			await player.skip();
			expect(player.now.track.uri).toBe("new");
			expect(player.error).toContain("another song by Artist");
			expect(audio.paused).toBe(false);
			// Choosing another song while it looks wins.
			player.error = null;
			await player.play({ uri: "seed", artist: "Artist" });
			const looking = player.skip();
			const chosen = player.play({ uri: "chosen", artist: "Someone" });
			await Promise.all([looking, chosen]);
			await Bun.sleep(0);
			expect(player.now.track.uri).toBe("chosen");
			// A playlist on repeat loops, so both buttons stay on.
			await player.playList("mix", [{ uri: "A", artist: "A" }, { uri: "B", artist: "B" }]);
			player.toggleRepeat();
			expect([player.canSkip, player.canGoBack]).toEqual([true, true]);
			player.signedOut();
			expect(player.canSkip).toBe(false);
		} finally {
			preferences.values.autoplay = false;
		}
	}));

test("local files crossfade without Spotify lookups, then streaming can resume", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const { preferences } = await import("../src/lib/preferences.svelte.ts");
		const { ramps } = counts;
		try {
			preferences.values.crossfade = true;
			await player.playList("local", [{ uri: "blob:first" }, { uri: "blob:second" }]);
			const local = counts.audio();
			Object.assign(local, { currentTime: 27, duration: 30, readyState: 4 });
			local.dispatchEvent(new Event("timeupdate"));
			await Bun.sleep(0);
			expect(player.now.track.uri).toBe("blob:second");
			expect(ramps).toEqual([0, 1]);
			expect(attempts()).toBe(0);
			await player.play({ uri: "online" });
			expect(attempts()).toBe(1);
			expect(audio.paused).toBe(false);
			expect(local.paused).toBe(true);
		} finally {
			preferences.values.crossfade = false;
		}
	}));

test("preference choices and switches survive reload, invalid choices and private mode do not", () =>
	withPlayer(async () => {
		const { preferences } = await import("../src/lib/preferences.svelte.ts");
		const previous = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
		let stored = '{}';
		Object.defineProperty(globalThis, "localStorage", { configurable: true, value: {
			getItem() { return stored; }, setItem(key, contents) { stored = contents; },
		} });
		try {
			const first = new preferences.constructor();
			first.choose("quality", "High");
			first.toggle("mono");
			first.privateSession = true;
			first.choose("level", "Loud");
			const second = new preferences.constructor();
			expect(second.values.quality).toBe("High");
			expect(second.values.mono).toBe(true);
			expect(second.privateSession).toBe(false);
			stored = '{"level":"unknown","quality":false,"autoAdvance":"yes"}';
			const invalid = new preferences.constructor();
			expect(invalid.values.level).toBe("Normal");
			expect(invalid.values.quality).toBe("Automatic");
			expect(invalid.values.autoAdvance).toBe(true);
		} finally {
			if (previous) Object.defineProperty(globalThis, "localStorage", previous);
			else delete globalThis.localStorage;
		}
	}));

test("restoring sign-in leaves playback idle until the listener selects a song", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await Bun.sleep(0);
		expect(player.checkingSession).toBe(false);
		expect(player.signedIn).toBe(true);
		expect(counts.certificates).toBe(0);
		expect(counts.licenses).toBe(0);
		expect(attempts()).toBe(0);
		expect(audio.paused).toBe(true);
		await player.play({ uri: "after-restore" });
		expect(counts.certificates).toBe(1);
	}));

test("a late status reply cannot reverse an explicit sign-out", () =>
	withPlayer(async (player) => {
		player.signedOut();
		await Bun.sleep(0);
		expect(player.signedIn).toBe(false);
		expect(player.checkingSession).toBe(false);
		expect(player.now).toBeNull();
	}));

test("a session ending during use parks the exact position and notifies once, with no background playback", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await Bun.sleep(0);
		player.connectAccount("original");
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }], 1);
		audio.readyState = 4;
		audio.duration = 180;
		audio.currentTime = 21;
		audio.dispatchEvent(new Event("playing"));
		audio.currentTime = 23.456;
		const ipc = window.__TAURI_INTERNALS__;
		const invoke = ipc.invoke;
		let active = false;
		const commands = [];
		ipc.invoke = async (command, args) => {
			commands.push(command);
			if (command === "auth_status") return active;
			return invoke(command, args);
		};
		counts.tick();
		await Bun.sleep(0);
		expect(player.error).toContain("Sign in again");
		expect(player.sessionInterrupted).toBe(true);
		expect(player.signedIn).toBe(false);
		expect(player.parked).toBe(true);
		expect(player.now.playing).toBe(false);
		expect(player.positionMs).toBe(23456);
		expect(player.index).toBe(1);
		expect(audio.paused).toBe(true);
		player.error = null;
		for (let i = 0; i < 4; i++) {
			counts.tick();
			await Bun.sleep(0);
		}
		expect(player.error).toBeNull();
		player.send({ action: "toggle" });
		await player.step(-1);
		expect(commands.every(cmd => cmd === "auth_status")).toBe(true);
		active = true;
		counts.tick();
		await Bun.sleep(0);
		expect(player.signedIn).toBe(true);
		// A previously confirmed account must match before un-parking.
		player.send({ action: "toggle" });
		expect(attempts()).toBe(1);
		player.connectAccount("original");
		expect(player.sessionInterrupted).toBe(false);
		expect(player.parked).toBe(true);
		expect(player.playlistUri).toBe("mix");
		expect(player.positionMs).toBe(23456);
		expect(attempts()).toBe(1);
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		audio.dispatchEvent(new Event("loadedmetadata"));
		expect(audio.currentTime).toBeCloseTo(23.456);
		expect(attempts()).toBe(2);
	}));

test("an HTTP 401 invalidates once and a late status response cannot undo it", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await Bun.sleep(0);
		player.connectAccount("first");
		const ipc = window.__TAURI_INTERNALS__;
		const invoke = ipc.invoke;
		let resolveStatus;
		let active = false;
		let calls = 0;
		ipc.invoke = async (command, args) => {
			if (command === "auth_status") {
				if (!calls++) return new Promise(resolve => { resolveStatus = resolve; });
				return active;
			}
			if (command === "resolve_media") throw { kind: "session_ended", message: "expired" };
			return invoke(command, args);
		};
		counts.tick();
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		resolveStatus(true);
		await Bun.sleep(0);
		expect(player.sessionInterrupted).toBe(true);
		expect(player.signedIn).toBe(false);
		expect(player.error).toContain("Sign in again");
		expect(player.queue.items.length).toBe(2);
		player.error = null;
		counts.tick();
		await Bun.sleep(0);
		expect(player.error).toBeNull();
		active = true;
		counts.tick();
		await Bun.sleep(0);
		player.connectAccount("another");
		expect(player.sessionInterrupted).toBe(false);
		expect(player.now).toBeNull();
		expect(player.queue.items.length).toBe(0);
		expect(counts.licenses).toBe(0);
	}));

test("a lost session cancels an automatic retry without forgetting a pending seek", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await Bun.sleep(0);
		await player.play({ uri: "limited" });
		player.send({ action: "seek", value: 8400 });
		const ipc = window.__TAURI_INTERNALS__;
		const invoke = ipc.invoke;
		ipc.invoke = (cmd, args) => cmd === "auth_status" ? Promise.resolve(false) : invoke(cmd, args);
		counts.tick();
		await Bun.sleep(0);
		expect(player.autoResume).toBe(false);
		expect(player.parked).toBe(true);
		expect(player.positionMs).toBe(8400);
		expect(attempts()).toBe(1);
		player.signedOut();
		expect(player.sessionInterrupted).toBe(false);
		expect(player.now).toBeNull();
		expect(player.queue.items.length).toBe(0);
		expect(player.error).toBeNull();
	}));

test("a local crossfade never starts a remote track early or after session loss", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const { preferences } = await import("../src/lib/preferences.svelte.ts");
		const before = preferences.values.crossfade;
		try {
			preferences.values.crossfade = true;
			await Bun.sleep(0);
			await player.playList("mixed", [{ uri: "blob:local" }, { uri: "online" }]);
			const local = counts.audio();
			Object.assign(local, { currentTime: 28, duration: 30, readyState: 4 });
			local.dispatchEvent(new Event("timeupdate"));
			await Bun.sleep(0);
			expect(attempts()).toBe(0);
			expect(counts.certificates).toBe(0);
			expect(player.index).toBe(0);
			const ipc = window.__TAURI_INTERNALS__;
			const invoke = ipc.invoke;
			ipc.invoke = (cmd, args) => cmd === "auth_status" ? Promise.resolve(false) : invoke(cmd, args);
			counts.tick();
			await Bun.sleep(0);
			expect(local.paused).toBe(false);
			expect(player.now.playing).toBe(true);
			local.ended = true;
			local.dispatchEvent(new Event("ended"));
			await Bun.sleep(0);
			expect(attempts()).toBe(0);
			// The online song is next, but waits for the user to sign in.
			expect(player.index).toBe(1);
			expect(player.parked).toBe(true);
		} finally { preferences.values.crossfade = before; }
	}));

test("a canceled selection ignores late events", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await player.play({ uri: "test" });
		needKey(audio);
		await Bun.sleep(0);
		expect(counts.sessions).toBe(1);
		player.send({ action: "toggle" });
		expect(audio.paused).toBe(true);
		session().dispatchEvent(Object.assign(new Event("webkitkeymessage"), { message: new Uint8Array([1]) }));
		await Bun.sleep(0);
		expect(counts.licenses).toBe(0);
	}));

const unlock = (counts, session) => {
	const ipc = window.__TAURI_INTERNALS__;
	const invoke = ipc.invoke;
	ipc.invoke = async (command, args) => {
		if (command !== "fairplay_license") return invoke(command, args);
		counts.licenses++;
		return [1];
	};
	return () => {
		session().update = () => {};
		session().dispatchEvent(Object.assign(new Event("webkitkeymessage"), { message: new Uint8Array([1]) }));
		return Bun.sleep(0);
	};
};

for (const late of ["before", "after"]) test(`pausing ${late} the key request never leaves a song stuck loading`, () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const answer = unlock(counts, session);
		await player.play({ uri: "A" });
		if (late === "after") {
			needKey(audio);
			await Bun.sleep(0);
		}
		player.send({ action: "toggle" });
		if (late === "before") {
			needKey(audio);
			await Bun.sleep(0);
		} else await answer();
		expect(audio.paused).toBe(true);
		expect(counts.licenses).toBe(0);
		// Play loads it again, so WebKit asks again. That costs one license, not two.
		const loads = counts.loads;
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		expect(counts.loads).toBeGreaterThan(loads);
		expect(audio.paused).toBe(false);
		needKey(audio);
		await Bun.sleep(0);
		await answer();
		expect(counts.licenses).toBe(1);
		expect(player.error).toBeNull();
	}));

test("a song that's already unlocked keeps playing when the session ends", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await Bun.sleep(0);
		const answer = unlock(counts, session);
		player.connectAccount("me");
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		needKey(audio);
		await Bun.sleep(0);
		await answer();
		Object.assign(audio, { readyState: 4, duration: 180, currentTime: 60 });
		audio.dispatchEvent(new Event("playing"));
		const ipc = window.__TAURI_INTERNALS__;
		const invoke = ipc.invoke;
		let active = false;
		ipc.invoke = async (command, args) => command === "auth_status" ? active : invoke(command, args);
		counts.tick();
		await Bun.sleep(0);
		expect(player.signedIn).toBe(false);
		expect(player.error).toContain("Sign in again");
		expect(audio.paused).toBe(false);
		expect(player.now.playing).toBe(true);
		player.send({ action: "toggle" });
		expect(audio.paused).toBe(true);
		player.send({ action: "toggle" });
		expect(audio.paused).toBe(false);
		// At the end, the next song waits for the sign-in without asking Spotify.
		const asked = attempts();
		audio.ended = true;
		audio.dispatchEvent(new Event("ended"));
		await Bun.sleep(0);
		expect(attempts()).toBe(asked);
		expect(player.now.track.uri).toBe("B");
		expect(player.parked).toBe(true);
		active = true;
		counts.tick();
		await Bun.sleep(0);
		player.connectAccount("me");
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		expect(player.parked).toBe(false);
		expect(player.now.track.uri).toBe("B");
		expect(player.error).toBeNull();
	}));

test("pressing Play after a refusal can unlock the song", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const answer = unlock(counts, session);
		const ipc = window.__TAURI_INTERNALS__;
		const invoke = ipc.invoke;
		let refuse = true;
		ipc.invoke = async (command, args) => {
			if (command === "fairplay_license" && refuse) {
				throw { kind: "playback_limited", message: { seconds: 30, estimated: true } };
			}
			return invoke(command, args);
		};
		await player.play({ uri: "A" });
		needKey(audio);
		await Bun.sleep(0);
		await answer();
		expect(player.autoResume).toBe(false);
		refuse = false;
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		needKey(audio);
		await Bun.sleep(0);
		await answer();
		expect(counts.licenses).toBe(1);
		expect(player.error).toBeNull();
	}));

test("the system's media controls get the song, its cover and working buttons", () =>
	withPlayer(async (player, audio) => {
		const { bindMediaKeys } = await import("../src/lib/mediaKeys.ts");
		const previous = new Map(["navigator", "MediaMetadata"].map((name) => [name, Object.getOwnPropertyDescriptor(globalThis, name)]));
		const handlers = {};
		const session = { metadata: null, playbackState: "none", setActionHandler(action, handler) {
			if (action === "stop") throw new TypeError("unsupported");
			handlers[action] = handler;
		} };
		Object.defineProperty(globalThis, "navigator", { configurable: true, value: { mediaSession: session } });
		Object.defineProperty(globalThis, "MediaMetadata", { configurable: true, value: class { constructor(about) { Object.assign(this, about); } } });
		window.addEventListener = window.removeEventListener = () => {};
		try {
			const keys = bindMediaKeys(() => {});
			const song = (uri) => ({ uri, title: `Song ${uri}`, artist: "Someone", album: "Album", artwork: "https://i.scdn.co/image/x" });
			await player.playList("mix", [song("A"), song("B")]);
			keys.show(player.now.track, true);
			expect(session.playbackState).toBe("playing");
			expect(session.metadata).toEqual({
				title: "Song A", artist: "Someone", album: "Album", artwork: [{ src: "https://i.scdn.co/image/x" }],
			});
			// WebKit drops the buttons between songs, so each one connects them again.
			delete handlers.nexttrack;
			handlers.previoustrack = null;
			keys.show(player.now.track, true);
			await handlers.nexttrack();
			await Bun.sleep(0);
			expect(player.now.track.uri).toBe("B");
			await handlers.previoustrack();
			await Bun.sleep(0);
			expect(player.now.track.uri).toBe("A");
			audio.readyState = 4;
			handlers.seekto({ seekTime: 42 });
			expect(player.positionMs).toBe(42_000);
			keys.show({ ...player.now.track, artwork: null }, false);
			expect(session.playbackState).toBe("paused");
			expect(session.metadata.artwork).toEqual([]);
			keys.show(undefined, false);
			expect([session.playbackState, session.metadata]).toEqual(["none", null]);
			keys.stop();
			expect(Object.values(handlers).every((handler) => handler === null)).toBe(true);
		} finally {
			for (const [name, value] of previous) {
				if (value) Object.defineProperty(globalThis, name, value);
				else delete globalThis[name];
			}
		}
	}));

test("podcast playback uses only publisher audio, including after pausing and seeking", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await Bun.sleep(0);
		const episode = { uri: "spotify:episode:abc", artist: "Studio", album: "Show", title: "Talk", durationMs: 300000 };
		player.prepare(episode);
		expect(counts.episode).toBeUndefined();
		await player.playList("spotify:show:xyz", [episode]);
		expect(counts.episode).toEqual({uri: episode.uri, show: "Show", publisher: "Studio", title: "Talk"});
		expect(audio.src).toBe("http://127.0.0.1:1234/test/episode");
		audio.readyState = 4;
		audio.dispatchEvent(new Event("playing"));
		expect(player.now.playing).toBe(true);
		needKey(audio);
		player.send({ action: "seek", value: 31000 });
		expect(audio.currentTime).toBe(31);
		player.send({ action: "toggle" });
		expect(audio.paused).toBe(true);
		player.send({ action: "toggle" });
		expect(audio.paused).toBe(false);
		expect(attempts()).toBe(0);
		expect(counts.certificates).toBe(0);
		expect(counts.sessions).toBe(0);
		expect(counts.licenses).toBe(0);
	}));

test("an old podcast lookup cannot replace a newer selection", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		let finish;
		counts.resolvePodcast = () => new Promise((done) => { finish = done; });
		const pending = player.play({ uri: "spotify:episode:slow", title: "Slow" });
		await player.play({ uri: "song" });
		finish("old");
		await pending;
		expect(audio.src).toBe("mock.m3u8");
		expect(player.now.track.uri).toBe("song");
	}));
