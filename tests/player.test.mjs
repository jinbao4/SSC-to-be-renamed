import { expect, test } from "bun:test";

async function withPlayer(run) {
	let audio, session, attempts = 0;
	class AudioStub extends EventTarget {
		constructor() { super(); audio = this; }
		paused = true;
		readyState = 0;
		load() { this.error = null; this.ended = false; }
		removeAttribute() {}
		webkitSetMediaKeys(keys) { this.webkitKeys = keys; }
		pause() { this.paused = true; this.dispatchEvent(new Event("pause")); }
		async play() { this.paused = false; this.dispatchEvent(new Event("play")); }
	}
	class Keys {
		createSession() {
			session = new EventTarget();
			session.close = () => {};
			return session;
		}
	}
	const previous = new Map(["window", "$state", "Audio", "HTMLMediaElement"].map(k => [k, globalThis[k]]));
	Object.assign(globalThis, {
		$state: value => value,
		Audio: AudioStub,
		HTMLMediaElement: { HAVE_FUTURE_DATA: 3 },
		window: {
			setInterval, clearInterval, WebKitMediaKeys: Keys,
			__TAURI_INTERNALS__: {
				async invoke(command, args) {
					switch (command) {
						case "auth_status": return true;
						case "now_playing": return null;
						case "resolve_media":
							attempts++;
							if (args.uri === "limited") throw { kind: "playback_limited", message: 90 };
							if (args.uri === "missing") throw { kind: "track_unavailable", message: "Unavailable" };
							if (args.uri === "offline") throw { kind: "network", message: "Offline" };
							return { playlistUrl: "mock.m3u8" };
						case "fairplay_certificate": return [1];
						case "fairplay_license": throw { kind: "network", message: "Mock HTTP 403" };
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
		await run(player, audio, () => session, () => attempts);
	} finally {
		cleanup?.();
		for (const [key, value] of previous) {
			if (value === undefined) delete globalThis[key];
			else globalThis[key] = value;
		}
	}
}

test("buffering, failed license, late decode error and retry", () =>
	withPlayer(async (player, audio, session, attempts) => {
		await player.play({ uri: "mock" });
		expect(player.buffering).toBe(true);
		expect(player.now.playing).toBe(false);
		const uri = Buffer.from("skd://ab", "utf16le");
		const initData = Buffer.alloc(4 + uri.length);
		initData.writeUInt32LE(uri.length);
		uri.copy(initData, 4);
		audio.dispatchEvent(Object.assign(new Event("webkitneedkey"), { initData }));
		await Bun.sleep(0);
		session().dispatchEvent(Object.assign(new Event("webkitkeymessage"), { message: new Uint8Array([1]) }));
		await Bun.sleep(0);
		expect(audio.paused).toBe(true);
		expect(player.buffering).toBe(false);
		audio.error = { code: 3 };
		audio.dispatchEvent(new Event("error"));
		expect(player.error).toContain("Mock HTTP 403");
		player.send({ action: "toggle" });
		await Bun.sleep(0);
		expect(attempts()).toBe(2);
		audio.readyState = 4;
		audio.dispatchEvent(new Event("playing"));
		expect(player.now.playing).toBe(true);
		expect(player.error).toBeNull();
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

test("a playback cooldown shows the local retry time and stops queue navigation", () =>
	withPlayer(async (player, audio, session, attempts) => {
		const original = Date.now;
		const now = new Date(2026, 11, 25, 16, 0, 0).getTime();
		try {
			Date.now = () => now;
			await player.playList("mix", [{ uri: "limited" }, { uri: "B" }]);
			expect(player.error).toContain("429");
			expect(player.error).toContain(new Date(now + 90_000).toLocaleTimeString());
			expect(attempts()).toBe(1);
			expect(player.index).toBe(0);
			expect(player.buffering).toBe(false);
			expect(audio.paused).toBe(true);
		} finally {
			Date.now = original;
		}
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

test("immediate next and previous use warm manifests without changing the current song early", () =>
	withPlayer(async (player, audio, session, attempts) => {
		await player.playList("mix", [{ uri: "A" }, { uri: "B" }]);
		audio.duration = 120;
		audio.readyState = 4;
		audio.currentTime = 0;
		audio.dispatchEvent(new Event("playing"));
		expect(attempts()).toBe(2);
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
		for (const uri of ["C", "D", "E", "F"]) player.prepare({ uri });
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
