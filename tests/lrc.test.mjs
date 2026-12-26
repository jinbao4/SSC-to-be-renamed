import assert from "node:assert/strict";
import { test } from "node:test";
import { activeLine, cue, formatTime, parseLrc, singingPace, timeWords } from "../src/lib/lrc.ts";

test("parses, sorts and repeats timed lines", () => {
	assert.deepEqual(parseLrc("[ar:Someone]\n[00:12.50]two\n[00:01.2][01:00.123]one\n"), [
		{ timeMs: 1200, text: "one" },
		{ timeMs: 12500, text: "two" },
		{ timeMs: 60123, text: "one" },
	]);
});

test("finds the active line", () => {
	const lines = parseLrc("[00:01.00]a\n[00:02.00]b");
	assert.equal(activeLine(lines, 999), -1);
	assert.equal(activeLine(lines, 1000), 0);
	assert.equal(activeLine(lines, 9000), 1);
});

test("formats time", () => {
	assert.equal(formatTime(61_900), "1:01");
	assert.equal(formatTime(-5), "0:00");
});

const at = (line, next) => timeWords({ timeMs: 1000, text: line }, next);
const longest = (words) => words.reduce((a, b) => (b.ms > a.ms ? b : a)).text;

test("spreads a line's words over its time", () => {
	const words = at("one two three", 3000);
	assert.deepEqual(words.map((word) => word.text), ["one", "two", "three"]);
	assert.equal(words[0].startMs, 1000);
	const last = words.at(-1);
	assert.ok(words[1].startMs > 1000 && last.startMs > words[1].startMs && last.startMs + last.ms <= 2801);
	// A long gap after the line doesn't slow the words down for ever.
	assert.ok(at("one two three", Infinity).every((word) => word.ms < 2000));
	assert.deepEqual(at("", 5000), []);
});

test("keeps to the song's own pace, and never runs into the next line", () => {
	const song = (gap) => Array.from({ length: 9 }, (_, i) => ({ timeMs: i * gap, text: "one two three four five six" }));
	const [fast, slow] = [singingPace(song(1000)), singingPace(song(2400))];
	assert.ok(fast < slow);
	// The same words before a long break start as they did in the rest of the song.
	const usual = timeWords(song(1000)[1], 2000, fast);
	const before = timeWords(song(1000)[1], 9000, fast);
	assert.deepEqual(before.map((word) => Math.round(word.startMs)), usual.map((word) => Math.round(word.startMs)));
	for (const next of [1200, 1500, 2500, 4000, 9000]) {
		const end = timeWords(song(1000)[1], next, slow).at(-1);
		assert.ok(end.startMs + end.ms <= next);
	}
	assert.equal(singingPace([]), singingPace(song(1000).slice(0, 3)));
});

test("holds long and stretched words", () => {
	assert.equal(longest(at("my imagination ran", 2500)), "imagination");
	assert.equal(longest(at("ohhhhh I love you", 6000)), "ohhhhh");
	assert.equal(longest(at("I will always sta-a-ay here", 6000)), "sta-a-ay");
	// With nothing stretched, the last word is held into the quiet.
	assert.equal(longest(at("take me to the sea", 6000)), "sea");
});

test("tells background voices from the main one", () => {
	const voices = (text) => at(text, 5000).map((word) => `${word.backing ? "-" : ""}${word.text}`).join(" ");
	assert.equal(voices("Call me (call me now) tonight"), "Call me -call -me -now tonight");
	assert.equal(voices("(Breaking it off)"), "-Breaking -it -off");
	assert.equal(voices("(ooh"), "-ooh");
	assert.equal(voices("friend(s) again"), "friend(s) again");
});

test("lines and words light up just before they're sung", () => {
	const lines = parseLrc("[00:10.00]one two\n[00:20.00]three");
	const words = lines.map((line, i) => timeWords(line, lines[i + 1]?.timeMs ?? Infinity));
	expect(cue(lines, words, 9000)).toEqual({ active: -1, sung: 0, waitMs: 700 });
	// The line gets ready first, then its words.
	expect(cue(lines, words, 9700)).toEqual({ active: 0, sung: 0, waitMs: 200 });
	expect(cue(lines, words, 9900).sung).toBe(1);
	expect(cue(lines, words, words[0][1].startMs - 100).sung).toBe(2);
	expect(cue(lines, words, 19_700).active).toBe(1);
	expect(cue(lines, words, 20_000).waitMs).toBe(Infinity);
	expect(cue([], [], 0)).toEqual({ active: -1, sung: 0, waitMs: Infinity });
});
