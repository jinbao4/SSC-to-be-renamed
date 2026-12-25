import assert from "node:assert/strict";
import { test } from "node:test";
import { contrast, parseColorIni, themeVars } from "../src/lib/theme.ts";

test("reads every scheme, colour form and comment style", () => {
	const ini = `\uFEFF; a comment
[Ocean]\r
text = FFFFFF ; white
Main               = #0f111a\r
button=255, 65, 81
card = fff

[light mode]
main = f5f7fa
text = 123354
`;
	assert.deepEqual(parseColorIni(ini), [
		{
			name: "Ocean",
			colors: { text: "#ffffff", main: "#0f111a", button: "#ff4151", card: "#ffffff" },
		},
		{ name: "light mode", colors: { main: "#f5f7fa", text: "#123354" } },
	]);
});

test("skips bad colours and schemes it can't use", () => {
	const ini = "main = 000000\n[a]\ntext = ${xrdb:color1}\nmain = nope\n[b]\nmain = 12345\ntext = 999,0,0\n";
	assert.deepEqual(parseColorIni(ini), []);
	assert.deepEqual(parseColorIni("not a theme"), []);
});

test("fills in the keys a theme leaves out", () => {
	const vars = themeVars({ main: "#000000", text: "#ffffff", accent: "#1db954" });
	assert.equal(vars["--spice-button"], "#1db954");
	assert.equal(vars["--spice-sidebar"], "#000000");
	assert.equal(vars["--spice-card"], "#000000");
	assert.equal(vars["--spice-highlight"], "#0f0f0f");
	assert.equal(themeVars({ main: "#303336" })["--spice-text"], "#ffffff");
	assert.equal(themeVars({ main: "#f5f7fa" })["--spice-text"], "#121212");
	assert.deepEqual(themeVars({}), {});
});

test("keeps text readable on awkward themes", () => {
	// Dribbblish: the accent is also the sidebar. Sleek: errors match the background.
	const vars = themeVars({
		main: "#000000",
		text: "#ffffff",
		sidebar: "#24b558",
		button: "#24b558",
		"notification-error": "#0a0a0a",
	});
	assert.equal(vars["--spice-sidebar"], "#000000");
	assert.ok(contrast(vars["--spice-notification-error"], "#000000") > 4.5);
	// StarryNight Sky: light surfaces and near-black subtext made for a picture background.
	const sky = themeVars({ main: "#000000", text: "#ffffff", card: "#95b3f8", subtext: "#040a18" });
	assert.equal(sky["--spice-card"], "#000000");
	assert.ok(contrast(sky["--spice-subtext"], "#000000") > 4.5);
	// A dark button on a dark theme gets the light text.
	assert.equal(themeVars({ main: "#1e2226", text: "#ffffff", button: "#4d5c78" })["--primary-foreground"], "#ffffff");
	// Readable choices are left alone.
	assert.equal(themeVars({ main: "#121212", text: "#ffffff", sidebar: "#000000", button: "#1ed760" })["--spice-sidebar"], "#000000");
});

test("tones the cover glow down on themes it would make hard to read", () => {
	const strong = themeVars({ main: "#121212", text: "#ffffff", subtext: "#b3b3b3", player: "#000000" });
	assert.ok(Number(strong["--ambience-opacity"]) >= 0.4);
	const light = themeVars({ main: "#eff1f5", text: "#4c4f69", subtext: "#5c5f77", player: "#dce0e8" });
	assert.ok(Number(light["--ambience-opacity"]) < 0.4);
});

test("every bundled Spicetify theme is usable and has its own name", async () => {
	const themes = parseColorIni(await Bun.file(new URL("../src/lib/spicetify.ini", import.meta.url)).text());
	assert.ok(themes.length > 100);
	assert.equal(new Set(themes.map((t) => t.name)).size, themes.length);
	for (const { name, colors } of themes) {
		const vars = themeVars(colors);
		assert.match(name, /^.+ \/ .+$/);
		assert.ok(contrast(vars["--spice-text"], vars["--spice-main"]) >= 4, name);
	}
});
