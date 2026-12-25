<script lang="ts">
	import TrackCard from "$lib/components/TrackCard.svelte";
	import { recents } from "$lib/recents.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";

	const recent = $derived(spotifyData.recentlyPlayed.length ? spotifyData.recentlyPlayed : recents.items);
</script>

<h1 class="text-3xl font-bold tracking-tight">Recently played</h1>

{#if recent.length}
	<div class="-mx-3 mt-4 grid grid-cols-[repeat(auto-fill,minmax(8.5rem,1fr))] gap-1">
		{#each recent as track (track.uri)}
			<TrackCard {track} />
		{/each}
	</div>
{:else}
	<p class="text-muted-foreground mt-6 text-sm">Songs you play show up here.</p>
{/if}
