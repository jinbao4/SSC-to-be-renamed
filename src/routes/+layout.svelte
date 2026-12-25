<script lang="ts">
	import "../app.css";
	import { onMount } from "svelte";
	import { prefersReducedMotion } from "svelte/motion";
	import { slide } from "svelte/transition";
	import { afterNavigate, onNavigate } from "$app/navigation";
	import { CircleAlert, X } from "@lucide/svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import NowPlayingPanel from "$lib/components/NowPlayingPanel.svelte";
	import PlayerBar from "$lib/components/PlayerBar.svelte";
	import Sidebar from "$lib/components/Sidebar.svelte";
	import TopBar from "$lib/components/TopBar.svelte";
	import * as Alert from "$lib/components/ui/alert";
	import * as Tooltip from "$lib/components/ui/tooltip";
	import { player } from "$lib/player.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { ui } from "$lib/ui.svelte";

	let { children } = $props();
	let main = $state<HTMLElement>();
	const duration = $derived(prefersReducedMotion.current ? 0 : 220);

	onMount(() => player.start());

	// Pull Spotify library/home data once signed in (falls back to local recents).
	$effect(() => {
		if (player.signedIn) void spotifyData.refresh();
		else spotifyData.clear();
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
		<div class="relative flex min-h-0 flex-1 gap-2 px-2">
			<Sidebar />
			<main
				bind:this={main}
				class="bg-background @container min-w-0 flex-1 overflow-y-auto rounded-xl p-6 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden [view-transition-name:page]"
			>
				{#if player.error}
					<div transition:slide={{ duration }}>
						<Alert.Root variant="destructive" class="mb-6 pr-12">
							<CircleAlert />
							<Alert.Description>{player.error}</Alert.Description>
							<Alert.Action class="top-1 right-1">
								<IconButton label="Dismiss" onclick={() => (player.error = null)}><X /></IconButton>
							</Alert.Action>
						</Alert.Root>
					</div>
				{/if}
				{@render children()}
			</main>
			{#if ui.nowPlayingOpen}
				<!-- Floats over the page in a small window instead of squeezing it. -->
				<div
					class="flex min-h-0 shrink-0 rounded-xl max-[900px]:absolute max-[900px]:inset-y-0 max-[900px]:right-2 max-[900px]:z-10 max-[900px]:shadow-2xl"
					transition:slide={{ axis: "x", duration }}
				>
					<NowPlayingPanel />
				</div>
			{/if}
		</div>
		<PlayerBar />
	</div>
</Tooltip.Provider>
