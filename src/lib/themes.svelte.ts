import schemes from "./spicetify.ini?raw";
import { parseColorIni, themeVars, type Theme } from "./theme";

const KEY = "ssc:themes";
/** No colours of its own: app.css already holds Marble's defaults. */
const DEFAULT: Theme = { name: "Marble", colors: {} };

export const builtIn: Theme[] = [
	DEFAULT,
	...parseColorIni(`
[Catppuccin Mocha]
text = cdd6f4
subtext = a6adc8
main = 1e1e2e
sidebar = 11111b
player = 11111b
card = 181825
button = cba6f7
button-active = d8bcfa
notification-error = f38ba8

[Catppuccin Latte]
text = 4c4f69
subtext = 5c5f77
main = eff1f5
main-elevated = ffffff
sidebar = dce0e8
player = dce0e8
card = e6e9ef
button = 8839ef
button-active = 7528dd
notification-error = d20f39

[Dracula]
text = f8f8f2
subtext = b8bcd0
main = 282a36
sidebar = 191a21
player = 191a21
card = 21222c
button = bd93f9
button-active = cfb0fb
notification-error = ff5555

[Gruvbox]
text = ebdbb2
subtext = bdae93
main = 282828
sidebar = 1d2021
player = 1d2021
card = 32302f
button = fabd2f
button-active = fbcb5c
notification-error = fb4934

[Nord]
text = eceff4
subtext = b4bdce
main = 2e3440
sidebar = 242933
player = 242933
card = 3b4252
button = 88c0d0
button-active = 9fd0de
notification-error = e58a93

[Rosé Pine]
text = e0def4
subtext = 908caa
main = 1f1d2e
sidebar = 191724
player = 191724
card = 26233a
button = ebbcba
button-active = f2d0ce
notification-error = eb6f92
`),
];

/** Community colour schemes, named "Theme / Scheme". */
export const spicetify: Theme[] = parseColorIni(schemes);

type Saved = { current: string; imported: Theme[] };

function load(): Saved {
	try {
		const saved = JSON.parse(localStorage.getItem(KEY) ?? "null") as Saved | null;
		if (saved && Array.isArray(saved.imported)) return saved;
	} catch {
		// Unreadable or unavailable storage just means the default theme.
	}
	return { current: DEFAULT.name, imported: [] };
}

class Themes {
	imported = $state.raw<Theme[]>([]);
	/** The chosen theme's name. */
	current = $state(DEFAULT.name);
	#applied: string[] = [];

	constructor() {
		const saved = load();
		this.imported = saved.imported;
		this.select(saved.current);
	}

	select(name: string) {
		const theme = [...builtIn, ...spicetify, ...this.imported].find((t) => t.name === name) ?? DEFAULT;
		this.current = theme.name;

		// Spicetify themes also change the layout: see themes.css.
		const { style, dataset } = document.documentElement;
		if (spicetify.includes(theme)) dataset.theme = theme.name.split(" / ")[0];
		else delete dataset.theme;
		for (const key of this.#applied) style.removeProperty(key);
		const vars = themeVars(theme.colors);
		for (const key in vars) style.setProperty(key, vars[key]);
		this.#applied = Object.keys(vars);
		this.#save();
	}

	/** Adds every colour scheme in a color.ini, switches to the first, and returns how many are new. */
	import(source: string): number {
		const found = parseColorIni(source);
		if (!found.length) {
			throw new Error("No colours found. Choose a Spicetify theme’s color.ini file.");
		}
		const all = [...builtIn, ...this.imported];
		const names = found.map(({ name, colors }) => {
			const same = all.find(
				(t) => t.name.replace(/ \(\d+\)$/, "") === name && sameColors(t.colors, colors),
			);
			if (same) return same.name;
			let unique = name;
			for (let n = 2; all.some((t) => t.name === unique); n++) unique = `${name} (${n})`;
			all.push({ name: unique, colors });
			return unique;
		});
		const added = all.length - builtIn.length - this.imported.length;
		this.imported = all.slice(builtIn.length);
		this.select(names[0]);
		return added;
	}

	/** Removes one imported theme, or all of them. */
	remove(name?: string) {
		this.imported = name ? this.imported.filter((t) => t.name !== name) : [];
		this.select(this.current);
	}

	#save() {
		try {
			localStorage.setItem(KEY, JSON.stringify({ current: this.current, imported: this.imported }));
		} catch {
			// The theme still applies; it just won't be remembered.
		}
	}
}

function sameColors(a: Theme["colors"], b: Theme["colors"]): boolean {
	const keys = Object.keys(a);
	return keys.length === Object.keys(b).length && keys.every((key) => a[key] === b[key]);
}

export const themes = new Themes();
