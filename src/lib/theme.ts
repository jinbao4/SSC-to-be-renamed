// Reads Spicetify color.ini files and turns a colour scheme into CSS variables.

/** Spicetify's own key names (`main`, `button-active`…) mapped to `#rrggbb`. */
export type Colors = Record<string, string>;
export type Theme = { name: string; colors: Colors };

/** Hex ("1db954", "#fff") or "r,g,b", the forms Spicetify accepts. */
function parseColor(value: string): string | null {
	const rgb = value.match(/^(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})\b/);
	if (rgb) {
		const parts = rgb.slice(1).map(Number);
		return parts.every((n) => n <= 255) ? toHex(parts) : null;
	}
	const hex = value.match(/^#?([\da-f]{6}|[\da-f]{3})(?![\da-z])/i)?.[1].toLowerCase();
	if (!hex) return null;
	return `#${hex.length === 3 ? [...hex].map((c) => c + c).join("") : hex}`;
}

/** Each `[section]` is one colour scheme. Ones without a `main` colour are skipped. */
export function parseColorIni(source: string): Theme[] {
	const themes: Theme[] = [];
	for (const raw of source.replace(/^\uFEFF/, "").split(/\r?\n/)) {
		const line = raw.trim();
		const section = line.match(/^\[(.+?)\]/);
		if (section) {
			themes.push({ name: section[1].trim(), colors: {} });
			continue;
		}
		const pair = line.match(/^([\w-]+)\s*=\s*(.+)$/);
		const color = pair && parseColor(pair[2]);
		const current = themes.at(-1);
		if (color && current) current.colors[pair[1].toLowerCase()] = color;
	}
	return themes.filter(({ colors }) => colors.main);
}

const channels = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
const toHex = (rgb: number[]) =>
	`#${rgb.map((n) => Math.round(n).toString(16).padStart(2, "0")).join("")}`;

function mix(from: string, to: string, amount: number): string {
	const b = channels(to);
	return toHex(channels(from).map((n, i) => n + (b[i] - n) * amount));
}

function luminance(hex: string): number {
	const [r, g, b] = channels(hex).map((n) => {
		const c = n / 255;
		return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
	});
	return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio, from 1 (identical) to 21 (black on white). */
export function contrast(a: string, b: string): number {
	const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
	return (hi + 0.05) / (lo + 0.05);
}

/**
 * How strongly a cover may tint the now-playing panel and player bar: the most that
 * still leaves text readable over a pure black or white one.
 */
function ambienceOpacity({ text, subtext, main, player }: Colors, light: boolean): number {
	const covers = ["#000000", light ? "#ffffff" : "#999999"];
	const readable = (opacity: number) =>
		[main, player].every((surface) =>
			covers.every((cover) => {
				const tinted = mix(surface, cover, opacity);
				const enough = Math.min(3.5, contrast(subtext, surface) * 0.75);
				return contrast(text, tinted) >= 4.5 && contrast(subtext, tinted) >= enough;
			}),
		);
	return [0.5, 0.4, 0.3, 0.2].find(readable) ?? 0.15;
}

/**
 * CSS variables for a theme. Most themes leave some keys out, or pick colours
 * that only work with their own user.css, so gaps and unreadable pairs are filled
 * from the theme's main colours.
 */
export function themeVars(colors: Colors): Record<string, string> {
	const { main } = colors;
	if (!main) return {};

	const light = luminance(main) > 0.4;
	const text = colors.text ?? (light ? "#121212" : "#ffffff");
	const button = colors.button ?? colors.accent ?? text;
	const full: Colors = {
		"button-active": colors["accent-active"] ?? button,
		...colors,
		text,
		button,
	};
	const surfaces = {
		card: main,
		highlight: mix(main, text, 0.06),
		"main-elevated": mix(main, text, 0.08),
		"highlight-elevated": mix(main, text, 0.11),
	};
	for (const [key, fallback] of Object.entries(surfaces)) {
		if (!full[key] || contrast(text, full[key]) < 3) full[key] = fallback;
	}
	if (!full.subtext || contrast(full.subtext, main) < 2) full.subtext = mix(text, main, 0.3);
	// Text and accents sit directly on these two.
	for (const key of ["sidebar", "player"]) {
		const color = full[key];
		if (!color || contrast(text, color) < 4.5 || contrast(button, color) < 1.5) full[key] = main;
	}
	const error = full["notification-error"];
	if (!error || contrast(error, main) < 3) {
		full["notification-error"] = light ? "#c4162a" : "#f3727f";
	}

	const vars = Object.fromEntries(Object.entries(full).map(([k, v]) => [`--spice-${k}`, v]));
	vars["--ambience-opacity"] = String(ambienceOpacity(full, light));
	vars["--ambience-brightness"] = light ? "1" : "0.6";
	vars["--primary-foreground"] = contrast(main, button) >= contrast(text, button) ? main : text;
	return vars;
}
