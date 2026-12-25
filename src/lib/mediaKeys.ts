import { player } from "./player.svelte";
import { preferences } from "./preferences.svelte";

export function bindMediaKeys(notify: (label: string) => void) {
	const commands = {
		play: () => { if (!player.now?.playing && !player.buffering) player.send({ action: "toggle" }); },
		pause: () => { if (player.now?.playing || player.buffering) player.send({ action: "toggle" }); },
		nexttrack: () => player.step(1),
		previoustrack: () => player.step(-1),
	};
	const labels = { play: "Play", pause: "Pause", nexttrack: "Next song", previoustrack: "Previous song" };
	function run(action: keyof typeof commands) {
		if (!player.now) return;
		if (action === "nexttrack" && !player.canNext || action === "previoustrack" && !player.canPrevious) return;
		commands[action]();
		if (preferences.values.mediaOverlay) notify(labels[action]);
	}
	function key(event: KeyboardEvent) {
		if (event.repeat || event.defaultPrevented) return;
		if (event.key === "MediaPlayPause") run(player.now?.playing || player.buffering ? "pause" : "play");
		else if (event.key === "MediaTrackNext") run("nexttrack");
		else if (event.key === "MediaTrackPrevious") run("previoustrack");
		else return;
		event.preventDefault();
	}
	const session = navigator.mediaSession;
	const registered: MediaSessionAction[] = [];
	for (const action of Object.keys(commands) as (keyof typeof commands)[]) {
		try {
			if (session) {
				session.setActionHandler(action, () => run(action));
				registered.push(action);
			}
		} catch {
			// Some WebKit versions expose only a subset of playback actions.
		}
	}
	window.addEventListener("keydown", key);
	return () => {
		window.removeEventListener("keydown", key);
		for (const action of registered) session.setActionHandler(action, null);
	};
}
