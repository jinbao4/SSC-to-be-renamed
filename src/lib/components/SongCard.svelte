<script lang="ts">
	import QueueActions from "$lib/components/QueueActions.svelte";
	import Play from "@lucide/svelte/icons/play";
	import { prepareTrack } from "$lib/actions";
	import Artwork from "$lib/components/Artwork.svelte";
	import ExplicitBadge from "$lib/components/ExplicitBadge.svelte";
	import { player } from "$lib/player.svelte";
	import type { Track } from "$lib/types";

	let { track, onclick }: { track: Track; onclick: () => void } = $props();
	const active = $derived(player.now?.track.uri === track.uri);
</script>

<div data-card class="bg-accent hover:bg-muted flex min-w-0 items-center rounded-lg pr-1">
<button
	class="group focus-visible:ring-ring/50 flex min-w-0 flex-1 items-center gap-3 overflow-hidden rounded-lg text-left transition-colors duration-200 outline-none focus-visible:ring-3"
	{@attach prepareTrack(track)}
	{onclick}
>
	<Artwork src={track.artwork} class="size-14 rounded-none" />
	<span class="min-w-0 flex-1">
		<span class="block truncate text-sm font-medium {active ? 'text-primary' : ''}">{track.title}</span>
		<span class="text-muted-foreground block truncate text-xs">{#if track.explicit}<ExplicitBadge />{/if}{track.artist}</span>
	</span>
	<Play class="size-4 shrink-0 fill-current opacity-0 transition-opacity duration-200 group-hover:opacity-100 group-focus-visible:opacity-100" aria-hidden="true" />
</button>
<QueueActions {track} />
</div>
