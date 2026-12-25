// Small cross-component UI state (no persistence needed).
class Ui {
	// Start closed in a narrow window, where the panel would squeeze the page.
	nowPlayingOpen = $state(typeof window !== "undefined" && window.innerWidth >= 1100);
	query = $state("");
}

export const ui = new Ui();
