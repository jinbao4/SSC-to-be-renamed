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
	const counts = { sessions: 0, certificates: 0, licenses: 0, loads: 0, qualities: [], audio: () => audio };
	class AudioStub extends EventTarget {
		constructor() { super(); audio = this; }
		paused = true;
		readyState = 0;
		load() { counts.loads++; this.error = null; this.ended = false; }
		removeAttribute() {}
		webkitSetMediaKeys(keys) { this.webkitKeys = keys; }
		pause() { this.paused = true; this.dispatchEvent(new Event("pause")); }
		async play() { this.paused = false; this.dispatchEvent(new Event("play")); }
	}
	class Keys {
		createSession() {
			counts.sessions++;
			session = new EventTarget();
			session.close = () => {};
			return session;
		}
	}
	const { setTimeout } = globalThis;
	const previous = new Map(["setTimeout", "window", "$state", "Audio", "HTMLMediaElement"].map(k => [k, globalThis[k]]));
	Object.assign(globalThis, {
		$state: value => value,
		// Skips wait half a second. Run that wait at once so the tests stay quick.
		setTimeout: (done, ms, ...args) => {
			if (ms === 500) counts.pauses = (counts.pauses ?? 0) + 1;
			return setTimeout(done, ms === 500 ? 0 : ms, ...args);
		},
		Audio: AudioStub,
		HTMLMediaElement: { HAVE_FUTURE_DATA: 3 },
		window: {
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
			throw { kind: "playback_limited", message: { seconds: 60, estimated: true } };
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

async function withKeptSongs(run) {
	const { preferences } = await import("../src/lib/preferences.svelte.ts");
	preferences.values.keepSongs = true;
	try { await withPlayer(run); } finally { preferences.values.keepSongs = false; }
}

test("each song is closed before the next one loads", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		const first = await listenTo(counts, session);
		let closed = false;
		first.session.close = () => (closed = true);
		const ipc = window.__TAURI_INTERNALS__;
		const invoke = ipc.invoke;
		let closedFirst;
		ipc.invoke = (command, args) => {
			if (command === "resolve_media") closedFirst = closed;
			return invoke(command, args);
		};
		await player.step(1);
		expect(closedFirst).toBe(true);
		// The same player is used again, so nothing of the first song is left open.
		expect(counts.audio()).toBe(first.audio);
		// Going back opens the song afresh instead of reviving the closed one.
		await player.step(-1);
		const again = await listenTo(counts, session);
		expect(again.session).not.toBe(first.session);
	}));

test("going back to a song that played doesn't load it again", () =>
	withKeptSongs(async (player, audio, session, attempts, counts) => {
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		const first = await listenTo(counts, session);
		let closed = 0;
		first.session.close = () => closed++;
		await player.step(1);
		expect(first.audio.paused).toBe(true);
		const second = await listenTo(counts, session);
		expect(second.audio).not.toBe(first.audio);
		expect(player.now.playing).toBe(true);
		// The song that was set aside can't change what's shown.
		first.audio.dispatchEvent(new Event("ended"));
		expect(player.now.track.uri).toBe("B");
		const sessions = counts.sessions;
		await player.step(-1);
		await player.step(1);
		await player.step(-1);
		expect(player.now.track.uri).toBe("A");
		expect(player.now.playing).toBe(true);
		expect(player.positionMs).toBe(0);
		expect(first.audio.paused).toBe(false);
		expect(second.audio.paused).toBe(true);
		expect([attempts(), counts.sessions, closed]).toEqual([2, sessions, 0]);
		player.signedOut();
		expect(closed).toBe(1);
		expect(first.audio.paused).toBe(true);
	}));

test("songs stay loaded all session, up to a limit", () =>
	withKeptSongs(async (player, audio, session, attempts, counts) => {
		await player.playList("mix", Array.from({ length: 17 }, (_, i) => ({ uri: `S${i}` })));
		const songs = [await listenTo(counts, session)];
		let closed = 0;
		songs[0].session.close = () => closed++;
		for (let i = 0; i < 16; i++) {
			await player.step(1);
			songs.push(await listenTo(counts, session));
		}
		expect(closed).toBe(1);
		expect(attempts()).toBe(17);
		for (const at of [1, 9, 4, 16]) await player.jumpTo(at);
		expect(attempts()).toBe(17);
		await player.jumpTo(0);
		expect(attempts()).toBe(18);
	}));

test("a kept song that has gone stale loads again where it was", () =>
	withKeptSongs(async (player, audio, session, attempts, counts) => {
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		const first = await listenTo(counts, session);
		await player.step(1);
		await listenTo(counts, session);
		await player.step(-1);
		expect(attempts()).toBe(2);
		first.audio.currentTime = 30;
		first.audio.dispatchEvent(new Event("timeupdate"));
		first.audio.error = { code: 2 };
		first.audio.dispatchEvent(new Event("error"));
		await Bun.sleep(0);
		expect(attempts()).toBe(3);
		expect(player.error).toBeNull();
		expect(player.now.track.uri).toBe("A");
		expect(player.positionMs).toBe(30_000);
		// Only once. A song that fails again says so.
		first.audio.error = { code: 2 };
		first.audio.dispatchEvent(new Event("error"));
		await Bun.sleep(0);
		expect(attempts()).toBe(3);
		expect(player.error).toContain("media error 2");
	}));

test("a loaded song still plays during a 429 wait", () =>
	withKeptSongs(async (player, audio, session, attempts, counts) => {
		await player.playList("mix", [{ uri: "A" }, { uri: "limited" }]);
		const first = await listenTo(counts, session);
		await player.step(1);
		expect(player.autoResume).toBe(true);
		await player.step(-1);
		expect(player.now.track.uri).toBe("A");
		expect(player.autoResume).toBe(false);
		expect(player.error).toBeNull();
		expect(first.audio.paused).toBe(false);
		expect(attempts()).toBe(2);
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
	});
	try {
		await withPlayer(async (player, audio) => {
			await Bun.sleep(0);
			player.connectAccount("me");
			await player.playList("", [song("one"), song("two")], 1);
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

test("a 429 suggests a wait unless Spotify gave one", async () => {
	const { errorText } = await import("../src/lib/api.ts");
	const text = (estimated) => errorText({ kind: "playback_limited", message: { seconds: 900, estimated } });
	expect(text(true)).toContain("about 15 minutes, but you can press Play");
	expect(text(false)).toContain("asked SSC to wait until");
});

test("a suggested wait never stops the user from trying", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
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
		expect(player.autoResume).toBe(true);
		expect(player.canTryNow).toBe(true);
		expect(player.error).toContain("30 seconds");
		// Nothing is asked for until the user does.
		counts.tick();
		await Bun.sleep(0);
		expect(attempts()).toBe(1);
		await player.tryNow();
		expect(attempts()).toBe(2);
		expect(player.canTryNow).toBe(true);
		// Another song can be tried too, and so can this one after cancelling.
		await player.step(1);
		expect(attempts()).toBe(3);
		expect(player.now.track.uri).toBe("B");
		player.send({ action: "toggle" });
		expect(player.autoResume).toBe(false);
		refuse = false;
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		expect(attempts()).toBe(4);
		expect(player.canTryNow).toBe(false);
		expect(player.error).toBeNull();
	}));

test("a wait that Spotify gave is still kept", () =>
	withPlayer(async (player, audio, session, attempts) => {
		await player.play({ uri: "limited" });
		expect(player.autoResume).toBe(true);
		expect(player.canTryNow).toBe(false);
		await player.tryNow();
		expect(attempts()).toBe(1);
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

test("SSC playback switches disable preparation, history and automatic advance", () =>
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

test("local files crossfade without Spotify lookups, then streaming can resume", () =>
	withPlayer(async (player, audio, session, attempts, counts) => {
		const { preferences } = await import("../src/lib/preferences.svelte.ts");
		const old = globalThis.AudioContext;
		const ramps = [];
		const node = () => ({
			connect(next) { return next; }, threshold: {}, ratio: {}, knee: {}, frequency: {},
			gain: { cancelScheduledValues() {}, setValueAtTime() {}, linearRampToValueAtTime(v) { ramps.push(v); } },
		});
		globalThis.AudioContext = class {
			createGain = node;
			createBiquadFilter = node;
			createDynamicsCompressor = node;
			createMediaElementSource = node;
			close() {}
			resume() {}
		};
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
			if (old === undefined) delete globalThis.AudioContext;
			else globalThis.AudioContext = old;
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
