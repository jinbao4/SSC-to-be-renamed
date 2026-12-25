<script lang="ts">
	import "../app.css";
	import { onMount, untrack } from "svelte";
	import { prefersReducedMotion } from "svelte/motion";
	import { slide } from "svelte/transition";
	import { afterNavigate, onNavigate } from "$app/navigation";
	import { toast } from "svelte-sonner";
	import NowPlayingPanel from "$lib/components/NowPlayingPanel.svelte";
	import PlayerBar from "$lib/components/PlayerBar.svelte";
	import Sidebar from "$lib/components/Sidebar.svelte";
	import TopBar from "$lib/components/TopBar.svelte";
	import { Toaster } from "$lib/components/ui/sonner";
	import * as Tooltip from "$lib/components/ui/tooltip";
	import { errorText } from "$lib/api";
	import { watchWindow } from "$lib/desktop";
	import { bindMediaKeys } from "$lib/mediaKeys";
	import { preferences } from "$lib/preferences.svelte";
	import { player } from "$lib/player.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { ui } from "$lib/ui.svelte";

	let { children } = $props();
	let main = $state<HTMLElement>();
	const duration = $derived(prefersReducedMotion.current ? 0 : 220);

	onMount(() => player.start());
	onMount(() => watchWindow((error) => toast.error(errorText(error))));
	onMount(() => bindMediaKeys((label) => toast(label, {
		id: "ssc-media-key", description: player.now?.track.title, duration: 1800,
	})));
	$effect(() => player.applyAudioSettings());

	// Pull Spotify library/home data once signed in (falls back to local recents).
	$effect(() => {
		if (player.signedIn) void spotifyData.refresh();
		else spotifyData.clear();
	});

	// Derived, so it only fires when the song changes and not on every time update.
	const playing = $derived(player.now?.track.uri);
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
			toast.error(message, { duration: 8000, onDismiss: clear, onAutoClose: clear }),
		);
		return () => {
			current = false;
			toast.dismiss(id);
		};
	});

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
	<div class="bg-sidebar text-foreground flex h-screen flex-col">
		<TopBar />
		<div class="relative flex min-h-0 flex-1 px-2">
			<!-- Margins, not a gap, so the space closes smoothly along with the panel. -->
			{#if preferences.values.showLibrary}
				<div class="mr-2 flex min-h-0 shrink-0" transition:slide={{ axis: "x", duration }}><Sidebar /></div>
			{/if}
			<main
				bind:this={main}
				class="bg-background @container min-w-0 flex-1 overflow-y-auto rounded-xl p-6 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden [view-transition-name:page]"
			>
				{@render children()}
			</main>
			{#if ui.nowPlayingOpen}
				<!-- Floats over the page in a small window instead of squeezing it. -->
				<div
					class="ml-2 flex min-h-0 shrink-0 rounded-xl max-[900px]:absolute max-[900px]:inset-y-0 max-[900px]:right-2 max-[900px]:z-10 max-[900px]:shadow-2xl"
					transition:slide={{ axis: "x", duration }}
				>
					<NowPlayingPanel />
				</div>
			{/if}
		</div>
		<PlayerBar />
	</div>
	<Toaster position="bottom-right" offset={{ bottom: 104, right: 16 }} closeButton />
</Tooltip.Provider>
