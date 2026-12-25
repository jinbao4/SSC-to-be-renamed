<script lang="ts">
	import Artwork from "$lib/components/Artwork.svelte";
	import { effects } from "$lib/effects.svelte";
	import { player } from "$lib/player.svelte";
	import { cn } from "$lib/utils";

	/** The playing song's cover. With the turntable effect it's a record that spins. */
	let { src, class: className }: { src?: string | null; class?: string } = $props();
	const spinning = $derived(!!player.now?.playing && !player.buffering);
</script>

{#if effects.record}
	<div class="relative aspect-square w-full shrink-0">
		<div class="record absolute inset-[2%] rounded-full shadow-2xl" style:animation-play-state={spinning ? "running" : "paused"}>
			<Artwork {src} class="absolute inset-[23%] rounded-full" />
			<span class="absolute inset-[48.5%] rounded-full bg-black ring-2 ring-white/25"></span>
		</div>
		<div class="shine absolute inset-[2%] rounded-full"></div>
		<!-- The arm rests beside the record and swings onto it when music plays. -->
		<div class="absolute top-[3%] right-[5%] h-[50%] w-[2%] origin-top transition-[rotate] duration-700 ease-in-out {spinning ? 'rotate-[15deg]' : 'rotate-[-9deg]'}">
			<span class="absolute inset-0 rounded-full bg-gradient-to-r from-zinc-200 to-zinc-500 shadow-lg"></span>
			<span class="absolute -top-[4%] left-1/2 aspect-square w-[420%] -translate-x-1/2 rounded-full bg-zinc-400 shadow-md ring-4 ring-zinc-700"></span>
			<span class="absolute -bottom-[2%] left-1/2 h-[15%] w-[240%] -translate-x-1/2 rounded-[3px] bg-zinc-300 shadow-md"></span>
		</div>
	</div>
{:else}
	<Artwork {src} class={cn("w-full", className)} />
{/if}

<style>
	.record {
		background:
			radial-gradient(circle, transparent 66%, #0a0a0a 67%),
			repeating-radial-gradient(circle, #0b0b0b 0 1.5px, #1d1d1d 1.5px 3px);
	}
	/* Light catching the grooves stays put while the record turns. */
	.shine {
		background: conic-gradient(from 20deg, transparent 0 8%, #fff2 14%, transparent 20% 56%, #fff2 64%, transparent 72%);
		mask: radial-gradient(circle, transparent 39%, #000 40%);
	}
	@media (prefers-reduced-motion: no-preference) {
		.record {
			animation: spin 9s linear infinite;
		}
	}
	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}
</style>
