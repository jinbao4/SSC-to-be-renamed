import { player } from "./player.svelte";
import { preferences } from "./preferences.svelte";
import type { Track } from "./types";

export function bindMediaKeys(notify: (label: string) => void) {
	const canPause = () => player.now?.playing || player.buffering || player.autoResume;
	const commands = {
		play: () => { if (!canPause()) player.send({ action: "toggle" }); },
		pause: () => { if (canPause()) player.send({ action: "toggle" }); },
		nexttrack: () => player.skip(),
		previoustrack: () => player.step(-1),
	};
	const labels = { play: "Play", pause: "Pause", nexttrack: "Next song", previoustrack: "Previous song" };
	function run(action: keyof typeof commands) {
		if (!player.now) return;
		if (action === "nexttrack" && !player.canSkip || action === "previoustrack" && !player.canGoBack) return;
		commands[action]();
		if (preferences.values.mediaOverlay) notify(labels[action]);
	}
	function key(event: KeyboardEvent) {
		if (event.repeat || event.defaultPrevented) return;
		if (event.key === "MediaPlayPause") run(canPause() ? "pause" : "play");
		else if (event.key === "MediaTrackNext") run("nexttrack");
		else if (event.key === "MediaTrackPrevious") run("previoustrack");
		else return;
		event.preventDefault();
	}
	const session = navigator.mediaSession;
	function handle(action: MediaSessionAction, handler: MediaSessionActionHandler | null) {
		try {
			session?.setActionHandler(action, handler);
		} catch {
			// Some WebKit versions expose only a subset of playback actions.
		}
	}
	const actions = Object.keys(commands) as (keyof typeof commands)[];
	function connect() {
		for (const action of actions) handle(action, () => run(action));
		handle("seekto", ({ seekTime }) => {
			if (seekTime !== undefined) player.send({ action: "seek", value: seekTime * 1000 });
		});
	}
	window.addEventListener("keydown", key);
	return {
		/** Tells the system what's playing, for its media controls. */
		show(track: Track | undefined, playing: boolean) {
			if (!session) return;
			session.playbackState = track ? (playing ? "playing" : "paused") : "none";
			if (!track) {
				session.metadata = null;
				return;
			}
			session.metadata = new MediaMetadata({
				title: track.title,
				artist: track.artist,
				album: track.album,
				artwork: track.artwork ? [{ src: track.artwork }] : [],
			});
			// WebKit forgets the buttons when nothing is loaded, so connect them for each song.
			if (playing) connect();
		},
		stop() {
			window.removeEventListener("keydown", key);
			for (const action of [...actions, "seekto"] as MediaSessionAction[]) handle(action, null);
		},
	};
}
