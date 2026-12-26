<script lang="ts">
	import { prefersReducedMotion } from "svelte/motion";
	import { fade } from "svelte/transition";
	import { paintGlow, tinyCover } from "$lib/glow";
	import { player } from "$lib/player.svelte";
	import { preferences } from "$lib/preferences.svelte";
	import { recents } from "$lib/recents.svelte";

	/** `bar` is a fainter version that fades in down the player bar, and `top` fades out down the top of a page. */
	let { shape = "full" }: { shape?: "full" | "bar" | "top" } = $props();

	const shapes = {
		full: "inset-0 opacity-(--ambience-opacity)",
		bar: "inset-0 opacity-[calc(var(--ambience-opacity)*0.4)] [mask-image:linear-gradient(#0000,#0003_25%,#0009_55%,#000)]",
		top: "inset-x-0 top-0 h-[34rem] opacity-[calc(var(--ambience-opacity)*0.5)] [mask-image:linear-gradient(#000,#000b_20%,#0007_40%,#0004_58%,#0002_74%,#00000009_88%,#0000)]",
	};

	// Soft blobs that drift like wax in a lava lamp. Each takes its colour from one
	// part of the cover. Rising and swaying take different times, so the path wanders
	// and doesn't visibly repeat. Times are in seconds.
	const blobs = [
		{ corner: [0, 0], left: "20%", rise: 46, sway: 64, start: 5 },
		{ corner: [1, 0], left: "80%", rise: 58, sway: 51, start: 31 },
		{ corner: [0, 1], left: "65%", rise: 53, sway: 76, start: 58 },
		{ corner: [1, 1], left: "35%", rise: 69, sway: 55, start: 80 },
	] as const;

	// A glow from the song's cover, behind whatever contains this.
	// With no song open, it comes from the last thing played.
	const cover = $derived.by(() => {
		if (player.now) return player.now.track.artwork;
		const last = recents.entries[0];
		return last && ("image" in last ? last.image : last.artwork);
	});
	const src = $derived(preferences.values.ambience ? cover : null);

	// The pictures stay tiny and are only stretched on screen, so these are plain scales.
	let width = $state(0);
	let height = $state(0);
	const blobScale = $derived(Math.min(480, Math.max(288, width * 0.6)) / 64);
	const baseScale = $derived((Math.max(width, height) * 1.5) / 48);

	function glow(src: string) {
		return (node: HTMLElement) => {
			let current = true;
			tinyCover(src).then((cover) => {
				if (!current) return;
				node.querySelectorAll("canvas").forEach((canvas, i) => paintGlow(canvas, cover, i ? blobs[i - 1].corner : undefined));
				node.setAttribute("data-loaded", "");
			}, () => { /* No cover, no glow. */ });
			return () => (current = false);
		};
	}
</script>

<div
	bind:clientWidth={width}
	bind:clientHeight={height}
	style:--blob={blobScale}
	style:--base={baseScale}
	aria-hidden="true"
	class="pointer-events-none absolute -z-10 overflow-hidden rounded-[inherit] {shapes[shape]}"
>
	{#key src}
		{#if src}
			<div
				class="absolute inset-0 opacity-0 transition-opacity duration-1000 data-loaded:opacity-100"
				out:fade|global={{ duration: prefersReducedMotion.current ? 0 : 1000 }}
				{@attach glow(src)}
			>
				<canvas width="48" height="48" class="base absolute top-1/2 left-1/2 brightness-(--ambience-brightness) saturate-200"></canvas>
				{#each blobs as blob (blob.start)}
					<div class="rise absolute inset-0" style:--time="{blob.rise}s" style:--start="-{blob.start}s">
						<div class="sway absolute inset-0" style:--time="{blob.sway}s" style:--start="-{blob.start}s">
							<canvas
								width="64"
								height="64"
								class="blob absolute top-1/2 brightness-(--ambience-brightness) saturate-200"
								style:left={blob.left}
							></canvas>
						</div>
					</div>
				{/each}
			</div>
		{/if}
	{/key}
</div>

<style>
	.base {
		transform: translate(-50%, -50%) scale(var(--base));
		will-change: transform;
	}

	.blob {
		transform: translate(-50%, -50%) scale(var(--blob));
		will-change: transform;
	}

	/* Only whole layers move, so nothing is drawn again and the motion stays cheap. */
	@media (prefers-reduced-motion: no-preference) {
		.rise,
		.sway {
			animation: rise var(--time) cubic-bezier(0.37, 0, 0.63, 1) var(--start) infinite alternate;
			will-change: transform;
		}

		.sway {
			animation-name: sway;
		}
	}

	@keyframes rise {
		from {
			transform: translateY(48%) scale(0.85);
		}
		to {
			transform: translateY(-48%) scale(1.15);
		}
	}

	@keyframes sway {
		from {
			transform: translateX(-28%);
		}
		to {
			transform: translateX(28%);
		}
	}
</style>
