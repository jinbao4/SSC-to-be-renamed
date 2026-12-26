<script lang="ts">
	import "../app.css";
	import { onMount, untrack } from "svelte";
	import { prefersReducedMotion } from "svelte/motion";
	import { slide } from "svelte/transition";
	import { afterNavigate, onNavigate } from "$app/navigation";
	import { toast } from "svelte-sonner";
	import PlayerBar from "$lib/components/PlayerBar.svelte";
	import SidePanel from "$lib/components/SidePanel.svelte";
	import Sidebar from "$lib/components/Sidebar.svelte";
	import Stars from "$lib/components/Stars.svelte";
	import Ambience from "$lib/components/Ambience.svelte";
	import { page } from "$app/state";
	import TopBar from "$lib/components/TopBar.svelte";
	import { Toaster } from "$lib/components/ui/sonner";
	import * as Tooltip from "$lib/components/ui/tooltip";
	import { desktop, errorText, setSpotifyPlaybackCapture } from "$lib/api";
	import { watchWindow } from "$lib/desktop";
	import { effects } from "$lib/effects.svelte";
	import { bindMediaKeys } from "$lib/mediaKeys";
	import { preferences } from "$lib/preferences.svelte";
	import { player } from "$lib/player.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { ui } from "$lib/ui.svelte";
	import { applyZoom, bindZoom } from "$lib/zoom";

	let { children } = $props();
	let main = $state<HTMLElement>();
	const duration = $derived(prefersReducedMotion.current ? 0 : 220);

	onMount(() => player.start());
	onMount(() => {
		if (desktop()) {
			void setSpotifyPlaybackCapture(preferences.values.spotifyPlaybackCapture)
				.catch((error) => toast.error(errorText(error)));
		}
	});
	onMount(bindZoom);
	$effect(() => void applyZoom(preferences.values.zoom).catch((error) => toast.error(errorText(error))));
	onMount(() => watchWindow((error) => toast.error(errorText(error))));
	$effect(() => player.applyAudioSettings());

	// Pull Spotify library/home data once signed in (falls back to local recents).
	$effect(() => {
		// Only signing in or out should start this, not the lists it fills.
		const signedIn = player.signedIn;
		untrack(() => {
			if (signedIn) void spotifyData.refresh();
			else spotifyData.clear();
		});
	});

	// Bring back the last queue, paused, once Spotify says whose it is.
	$effect(() => {
		const account = spotifyData.profile?.account;
		if (account && player.signedIn) untrack(() => player.connectAccount(account));
	});
	$effect(() => {
		void [preferences.values.rememberQueue, preferences.privateSession];
		untrack(() => player.updateHistorySettings());
	});

	// Opening the lyrics hides the right-hand panel until they close.
	$effect.pre(() => ui.setLyrics(page.url.pathname === "/lyrics"));

	// Derived, so it only fires when the song changes and not on every time update.
	const playing = $derived(player.now?.track.uri);
	const isPlaying = $derived(!!player.now?.playing);
	$effect(() => {
		const keys = bindMediaKeys((label) => toast(label, {
			id: "ssc-media-key", description: untrack(() => player.now?.track.title), duration: 1800,
		}));
		$effect(() => {
			void playing;
			keys.show(untrack(() => player.now?.track), isPlaying);
		});
		return keys.stop;
	});
	$effect(() => {
		if (playing && untrack(() => preferences.values.openNowPlaying)) ui.nowPlayingOpen = true;
	});

	// Errors pop up as a note. Closing it, or the next action, clears the error.
	$effect(() => {
		const message = player.error;
		if (!message) return;
		let current = true;
		const clear = () => {
			if (current) player.error = null;
		};
		const id = untrack(() =>
			toast.error(message, { id: "ssc-player-error", duration: 8000, onDismiss: clear, onAutoClose: clear }),
		);
		return () => {
			current = false;
			toast.dismiss(id);
		};
	});

	// These pages already glow with the colours of what they show.
	const ownColours = ["/lyrics", "/playlist", "/artist", "/album"];

	// Cross-fade between pages where the webview supports it.
	onNavigate((navigation) => {
		if (!document.startViewTransition || prefersReducedMotion.current) return;
		return new Promise((resolve) => {
			const transition = document.startViewTransition(async () => {
				resolve();
				await navigation.complete;
			});
			// A quick second navigation skips the first fade; that's expected.
			transition.ready.catch(() => {});
		});
	});

	// The page scrolls inside <main>, which SvelteKit doesn't reset itself.
	// Again next frame, in case the lyrics were still scrolling smoothly.
	afterNavigate(() => {
		main?.scrollTo(0, 0);
		requestAnimationFrame(() => main?.scrollTo(0, 0));
	});
</script>

<Tooltip.Provider delayDuration={400}>
	<div data-shell data-stars={effects.stars || undefined} class="bg-sidebar text-foreground fixed inset-0 isolate flex flex-col overflow-hidden">
		{#if effects.stars}<Stars />{/if}
		<TopBar />
		<div class="relative flex min-h-0 flex-1 px-(--gap) pb-(--gap)">
			<Sidebar />
			<main
				bind:this={main}
				data-part="page"
				class="bg-background @container relative isolate min-w-0 flex-1 overflow-y-auto rounded-(--panel-radius) p-6 [view-transition-name:page]"
			>
				{#if !ownColours.includes(page.url.pathname)}<Ambience shape="top" />{/if}
				{@render children()}
			</main>
			{#if ui.panel}
				<!-- Floats over the page in a small window instead of squeezing it. -->
				<div
					class="ml-(--gap) flex min-h-0 shrink-0 rounded-(--panel-radius) max-[900px]:absolute max-[900px]:inset-y-0 max-[900px]:right-2 max-[900px]:z-10 max-[900px]:shadow-2xl"
					transition:slide={{ axis: "x", duration }}
				>
					<SidePanel />
				</div>
			{/if}
		</div>
		<PlayerBar />
	</div>
	<Toaster position="bottom-right" offset={{ bottom: 104, right: 16 }} closeButton />
</Tooltip.Provider>
