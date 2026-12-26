import { expect, test } from "bun:test";
import { nextGreeting } from "../src/lib/greeting.ts";

test("Home never greets you the same way twice in a row", () => {
	const saved = new Map();
	const before = globalThis.localStorage;
	globalThis.localStorage = { getItem: (key) => saved.get(key) ?? null, setItem: (key, value) => saved.set(key, value) };
	try {
		const seen = [];
		for (let i = 0; i < 300; i++) seen.push(nextGreeting(9));
		expect(seen.some((text, i) => i > 0 && text === seen[i - 1])).toBe(false);
		expect(new Set(seen).size).toBeGreaterThan(8);
		expect(seen).toContain("Good morning");
		expect(seen).not.toContain("Good evening");
		// The very first and very last choices are both real greetings.
		expect(nextGreeting(20, () => 0)).toBeTruthy();
		expect(nextGreeting(20, () => 0.999999)).toBeTruthy();
	} finally {
		globalThis.localStorage = before;
	}
});
