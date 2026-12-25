<script lang="ts">
	import { prefersReducedMotion } from "svelte/motion";
	import { fade } from "svelte/transition";
	import { player } from "$lib/player.svelte";
	import { preferences } from "$lib/preferences.svelte";

	/** `soft` is a fainter version, for the player bar. */
	let { soft = false }: { soft?: boolean } = $props();

	// A glow from the song's cover, behind whatever contains this. Only while it plays.
	const src = $derived(
		preferences.values.ambience && player.now?.playing ? player.now.track.artwork : null,
	);
</script>

<div
	aria-hidden="true"
	class="pointer-events-none absolute inset-0 -z-10 overflow-hidden rounded-[inherit] {soft
		? 'opacity-[calc(var(--ambience-opacity)*0.4)]'
		: 'opacity-(--ambience-opacity)'}"
>
	{#key src}
		{#if src}
			<img
				{src}
				alt=""
				class="absolute inset-0 size-full scale-150 transform-gpu object-cover opacity-0 blur-3xl brightness-(--ambience-brightness) saturate-200 transition-opacity duration-1000 data-loaded:opacity-100"
				onload={(e) => e.currentTarget.setAttribute("data-loaded", "")}
				out:fade|global={{ duration: prefersReducedMotion.current ? 0 : 1000 }}
			/>
		{/if}
	{/key}
</div>
