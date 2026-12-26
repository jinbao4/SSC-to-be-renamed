<script lang="ts">
	import QueueActions from "$lib/components/QueueActions.svelte";
	import ExplicitBadge from "$lib/components/ExplicitBadge.svelte";
	import Play from "@lucide/svelte/icons/play";
	import { playTrack, prepareTrack } from "$lib/actions";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import { player } from "$lib/player.svelte";
	import type { Track } from "$lib/types";

	let { track }: { track: Track } = $props();
	const active = $derived(player.now?.track.uri === track.uri);
</script>

<div class="group/card relative min-w-0">
<!-- The button covers the card. The names sit on top of it, so they can be links. -->
<div class="group hover:bg-accent relative flex w-full min-w-0 flex-col gap-3 rounded-xl p-3 transition-colors duration-200">
	<button
		class="focus-visible:ring-ring/50 absolute inset-0 rounded-xl outline-none focus-visible:ring-3"
		aria-label={`Play ${track.title} by ${track.artist}${track.explicit ? ", explicit" : ""}`}
		{@attach prepareTrack(track)}
		onclick={() => playTrack(track)}
	></button>
	<span class="pointer-events-none relative block w-full">
		<Artwork src={track.artwork} class="w-full rounded-lg" />
		<span
			class="bg-primary text-primary-foreground absolute right-2 bottom-2 grid size-11 translate-y-2 place-items-center rounded-xl opacity-0 shadow-lg transition duration-300 ease-out group-hover:translate-y-0 group-hover:opacity-100 group-focus-within:translate-y-0 group-focus-within:opacity-100"
			aria-hidden="true"
		>
			<Play class="size-5 translate-x-px fill-current" />
		</span>
	</span>
	<span class="pointer-events-none relative block w-full min-w-0">
		<span class="block truncate text-sm font-medium {active ? 'text-primary' : ''}">{track.title}</span>
		<span class="text-muted-foreground mt-0.5 block truncate text-xs">{#if track.explicit}<ExplicitBadge />{/if}<ArtistLinks {track} /></span>
	</span>
</div>
<QueueActions {track} class="absolute top-4 right-4 bg-black/70 text-white opacity-0 group-hover/card:opacity-100 group-focus-within/card:opacity-100 hover:bg-black/90 hover:text-white data-[state=open]:opacity-100" />
</div>
