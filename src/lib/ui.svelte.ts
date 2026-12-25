function initialPanel() {
	if (typeof window === "undefined" || window.innerWidth < 1100) return false;
	try { return localStorage.getItem("ssc:nowPlayingOpen") !== "false"; }
	catch { return true; }
}

class Ui {
	queueOpen = $state(false);
	// Start closed in a narrow window, where the panel would squeeze the page.
	#open = $state(initialPanel());
	get nowPlayingOpen() { return this.#open; }
	set nowPlayingOpen(open: boolean) {
		this.#open = open;
		try { localStorage.setItem("ssc:nowPlayingOpen", String(open)); } catch { /* Session only. */ }
	}
	query = $state("");
}

export const ui = new Ui();
