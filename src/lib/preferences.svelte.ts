const key = "ssc:preferences";
const defaults = {
	showMixes: true,
	hideExplicitSearch: false,
	autoAdvance: true,
	preload: true,
	saveRecents: true,
};
export type Preference = keyof typeof defaults;

function load() {
	const values = { ...defaults };
	try {
		const stored = JSON.parse(localStorage.getItem(key) ?? "{}");
		for (const name of Object.keys(values) as Preference[]) {
			if (typeof stored?.[name] === "boolean") values[name] = stored[name];
		}
	} catch {
		// Storage can be unavailable or contain an older, unreadable value.
	}
	return values;
}

class Preferences {
	values = $state(load());
	saveFailed = $state(false);

	toggle(name: Preference) {
		this.values[name] = !this.values[name];
		try {
			localStorage.setItem(key, JSON.stringify(this.values));
			this.saveFailed = false;
		} catch {
			this.saveFailed = true;
		}
	}
}

export const preferences = new Preferences();
