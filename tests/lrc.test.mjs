import assert from "node:assert/strict";
import { test } from "node:test";
import { activeLine, formatTime, parseLrc, singingPace, sungWords } from "../src/lib/lrc.ts";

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

test("lights up words across a line", () => {
	const line = { timeMs: 1000, text: "one two three" };
	assert.equal(sungWords(line, 3000, 1000), 1);
	assert.equal(sungWords(line, 3000, 1900), 2);
	assert.equal(sungWords(line, 3000, 3000), 3);
	assert.equal(Math.round(singingPace(line, 3000) * (line.text.length + 1)), 1800);
	// A long gap after the line doesn't slow the words down.
	assert.equal(sungWords(line, Infinity, 3100), 3);
	assert.equal(sungWords({ timeMs: 0, text: "" }, 5000, 100), 0);
});
