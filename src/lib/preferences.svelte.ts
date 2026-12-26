const key = "ssc:preferences";
const defaults = {
	showMixes: true,
	hideExplicitSearch: false,
	autoAdvance: true,
	preload: true,
	saveRecents: true,
	rememberQueue: true,
	compactLibrary: false,
	slimLibrary: false,
	openNowPlaying: false,
	ambience: true,
	autoQuality: true,
	showLocalFiles: false,
	mediaOverlay: true,
	spotifyPlaybackCapture: true,
	minimizeOnClose: false,
	autoplay: false,
	mono: false,
	normalize: false,
	crossfade: false,
};

export const choices = {
	quality: ["Automatic", "Low", "Normal", "High"],
	level: ["Normal", "Quiet", "Loud"],
	startup: ["No", "Minimized", "Yes"],
	equalizer: ["Off", "Bass boost", "Vocals", "Treble boost"],
	effect: ["Match theme", "Off", "Starry sky", "Turntable", "Both"],
} as const;

/** Percent. The normal size is a little under 100 so more fits in the window. */
export const zoom = { normal: 85, min: 60, max: 140, step: 5 };

export type Preference = keyof typeof defaults;
export type Choice = keyof typeof choices;
type Values = typeof defaults & { zoom: number } & { [K in Choice]: (typeof choices)[K][number] };
export type Quality = Values["quality"];

function load() {
	const values: Values = { ...defaults, zoom: zoom.normal, quality: "Automatic", level: "Normal", startup: "No", equalizer: "Off", effect: "Match theme" };
	try {
		const stored = JSON.parse(localStorage.getItem(key) ?? "{}");
		for (const name of Object.keys(defaults) as Preference[]) {
			if (typeof stored?.[name] === "boolean") values[name] = stored[name];
		}
		if (!values.saveRecents && typeof stored?.rememberQueue !== "boolean") values.rememberQueue = false;
		for (const name of Object.keys(choices) as Choice[]) {
			if ((choices[name] as readonly string[]).includes(stored?.[name])) {
				Object.assign(values, { [name]: stored[name] });
			}
		}
		if (stored?.zoom >= zoom.min && stored?.zoom <= zoom.max) values.zoom = Number(stored.zoom);
	} catch {
		// Storage can be unavailable or contain an older, unreadable value.
	}
	return values;
}

class Preferences {
	values = $state(load());
	saveFailed = $state(false);
	privateSession = $state(false);

	toggle(name: Preference) {
		this.values[name] = !this.values[name];
		this.save();
	}

	choose(name: Choice, value: string) {
		if (!(choices[name] as readonly string[]).includes(value)) return;
		Object.assign(this.values, { [name]: value });
		this.save();
	}

	zoomBy(steps: number) {
		this.values.zoom = Math.min(zoom.max, Math.max(zoom.min, this.values.zoom + steps * zoom.step));
		this.save();
	}

	resetZoom() {
		this.values.zoom = zoom.normal;
		this.save();
	}

	private save() {
		try {
			localStorage.setItem(key, JSON.stringify(this.values));
			this.saveFailed = false;
		} catch {
			this.saveFailed = true;
		}
	}
}

export const preferences = new Preferences();
