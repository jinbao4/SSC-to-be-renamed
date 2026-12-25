<script lang="ts">
	import ExplicitBadge from "$lib/components/ExplicitBadge.svelte";
	import { Play } from "@lucide/svelte";
	import { playTrack, prepareTrack } from "$lib/actions";
	import Artwork from "$lib/components/Artwork.svelte";
	import { player } from "$lib/player.svelte";
	import type { Track } from "$lib/types";

	let { track }: { track: Track } = $props();
	const active = $derived(player.now?.track.uri === track.uri);
</script>

<button
	class="group hover:bg-accent focus-visible:ring-ring/50 flex min-w-0 flex-col gap-3 rounded-xl p-3 text-left transition-colors duration-200 outline-none focus-visible:ring-3"
	{@attach prepareTrack(track)}
	onclick={() => playTrack(track)}
>
	<span class="relative block w-full">
		<Artwork src={track.artwork} class="w-full rounded-lg" />
		<span
			class="bg-primary text-primary-foreground absolute right-2 bottom-2 grid size-11 translate-y-2 place-items-center rounded-full opacity-0 shadow-lg transition duration-300 ease-out group-hover:translate-y-0 group-hover:opacity-100 group-focus-visible:translate-y-0 group-focus-visible:opacity-100"
			aria-hidden="true"
		>
			<Play class="size-5 translate-x-px fill-current" />
		</span>
	</span>
	<span class="block w-full min-w-0">
		<span class="block truncate text-sm font-medium {active ? 'text-primary' : ''}">{track.title}</span>
		<span class="text-muted-foreground mt-0.5 block truncate text-xs">{#if track.explicit}<ExplicitBadge />{/if}{track.artist}</span>
	</span>
</button>
