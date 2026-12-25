<script lang="ts">
	import { cubicOut } from "svelte/easing";
	import { prefersReducedMotion } from "svelte/motion";
	import { fade, fly } from "svelte/transition";
	import Ambience from "$lib/components/Ambience.svelte";
	import NowPlayingPanel from "$lib/components/NowPlayingPanel.svelte";
	import QueuePanel from "$lib/components/QueuePanel.svelte";
	import { ui } from "$lib/ui.svelte";

	const still = $derived(prefersReducedMotion.current);
	const arrive = $derived({ y: still ? 0 : 14, duration: still ? 0 : 320, delay: still ? 0 : 70, easing: cubicOut });
	const leave = $derived({ duration: still ? 0 : 160 });
</script>

<!-- The panel and its colours stay put. Both views share one grid cell, so they fade across in place. -->
<aside
	aria-label={ui.queueOpen ? "Play queue" : "Now playing"}
	data-part="now-playing"
	class="bg-background [--muted-foreground:color-mix(in_oklab,var(--foreground)_80%,transparent)] relative isolate grid w-80 shrink-0 grid-cols-[minmax(0,1fr)] grid-rows-[minmax(0,1fr)] overflow-hidden rounded-(--panel-radius)"
>
	<Ambience />
	{#if ui.queueOpen}
		<div class="col-start-1 row-start-1 flex min-h-0 flex-col" in:fly={arrive} out:fade={leave}><QueuePanel /></div>
	{:else}
		<div class="col-start-1 row-start-1 flex min-h-0 flex-col" in:fly={arrive} out:fade={leave}><NowPlayingPanel /></div>
	{/if}
</aside>
