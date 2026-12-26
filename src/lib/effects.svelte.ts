import { preferences } from "./preferences.svelte";
import { themes } from "./themes.svelte";

// Two of Spicetify's themes are more than colours. These are Marble's own versions of
// what they do, and Settings can turn either on with any theme.
function on(theme: string, name: string) {
	const chosen = preferences.values.effect;
	if (chosen === "Match theme") return themes.current.startsWith(`${theme} / `);
	return chosen === name || chosen === "Both";
}

export const effects = {
	get stars() {
		return on("Starry Night", "Starry sky");
	},
	get record() {
		return on("Turntable", "Turntable");
	},
};
