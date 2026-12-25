<script lang="ts">
	import RecentCard from "$lib/components/RecentCard.svelte";
	import { recents } from "$lib/recents.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";

	const recent = $derived(spotifyData.recentlyPlayed.length ? spotifyData.recentlyPlayed : recents.entries);
</script>

<h1 class="text-3xl font-bold tracking-tight">Recently played</h1>

{#if recent.length}
	<div class="-mx-3 mt-4 grid grid-cols-[repeat(auto-fill,minmax(8.5rem,1fr))] gap-1">
		{#each recent as entry (entry.uri)}
			<RecentCard {entry} />
		{/each}
	</div>
{:else}
	<p class="text-muted-foreground mt-6 text-sm">Songs and playlists you play show up here.</p>
{/if}
