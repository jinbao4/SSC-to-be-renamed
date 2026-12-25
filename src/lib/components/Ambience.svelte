<script lang="ts">
	import { prefersReducedMotion } from "svelte/motion";
	import { fade } from "svelte/transition";
	import { player } from "$lib/player.svelte";
	import { preferences } from "$lib/preferences.svelte";
	import { recents } from "$lib/recents.svelte";

	/** `bar` is a fainter version for the player bar, and `top` fades out down the top of a page. */
	let { shape = "full" }: { shape?: "full" | "bar" | "top" } = $props();

	const shapes = {
		full: "inset-0 opacity-(--ambience-opacity)",
		bar: "inset-0 opacity-[calc(var(--ambience-opacity)*0.4)]",
		top: "inset-x-0 top-0 h-96 opacity-[calc(var(--ambience-opacity)*0.5)] [mask-image:linear-gradient(black,transparent)]",
	};

	// A glow from the song's cover, behind whatever contains this.
	// With no song open, it comes from the last thing played.
	const cover = $derived.by(() => {
		if (player.now) return player.now.track.artwork;
		const last = recents.entries[0];
		return last && ("image" in last ? last.image : last.artwork);
	});
	const src = $derived(preferences.values.ambience ? cover : null);
</script>

<div
	aria-hidden="true"
	class="pointer-events-none absolute -z-10 overflow-hidden rounded-[inherit] {shapes[shape]}"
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
