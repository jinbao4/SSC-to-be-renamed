function initialPanel() {
	if (typeof window === "undefined" || window.innerWidth < 1100) return false;
	try { return localStorage.getItem("ssc:nowPlayingOpen") !== "false"; }
	catch { return true; }
}

class Ui {
	#queue = $state(false);
	#lyrics = $state(false);
	// The lyrics take the whole width. The panel comes back when they close.
	#hidden = $state(false);
	get queueOpen() { return this.#queue; }
	set queueOpen(open: boolean) {
		this.#queue = open;
		this.#hidden = !open && this.#lyrics;
	}
	// Start closed in a narrow window, where the panel would squeeze the page.
	#open = $state(initialPanel());
	get nowPlayingOpen() { return this.#open; }
	set nowPlayingOpen(open: boolean) {
		this.#open = open;
		try { localStorage.setItem("ssc:nowPlayingOpen", String(open)); } catch { /* Session only. */ }
	}
	/** What the right-hand panel shows now, if anything. */
	get panel() {
		if (this.#hidden) return null;
		return this.#queue ? "queue" : this.#open ? "playing" : null;
	}

	toggleNowPlaying() {
		const open = this.panel !== "playing";
		this.#queue = false;
		this.#hidden = !open && this.#lyrics;
		// Closing it over the lyrics doesn't change how the other pages look.
		if (open || !this.#lyrics) this.nowPlayingOpen = open;
	}

	setLyrics(open: boolean) {
		if (open === this.#lyrics) return;
		this.#lyrics = open;
		this.#hidden = open;
	}
	query = $state("");
	podcastSearch = $state(false);
}

export const ui = new Ui();
