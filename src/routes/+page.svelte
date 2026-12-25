<script lang="ts">
	import Artwork from "$lib/components/Artwork.svelte";
	import PlaylistCard from "$lib/components/PlaylistCard.svelte";
	import TrackCard from "$lib/components/TrackCard.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { preferences } from "$lib/preferences.svelte";
	import { player } from "$lib/player.svelte";
	import { recents } from "$lib/recents.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";

	const greeting = (() => {
		const h = new Date().getHours();
		if (h < 12) return "Good morning";
		if (h < 18) return "Good afternoon";
		return "Good evening";
	})();

	// Prefer Spotify's recently played; fall back to the local list until the
	// endpoint is connected.
	const recent = $derived(
		spotifyData.recentlyPlayed.length ? spotifyData.recentlyPlayed : recents.items,
	);
	const grid = "grid grid-cols-2 @lg:grid-cols-3 @3xl:grid-cols-6";
</script>

<h1 class="text-3xl font-bold tracking-tight">{greeting}</h1>

{#if spotifyData.library.length}
	<div class="mt-6 grid grid-cols-2 gap-2 @3xl:grid-cols-4">
		{#each spotifyData.library.slice(0, 8) as playlist (playlist.uri)}
			<a
				href={`/playlist?uri=${encodeURIComponent(playlist.uri)}`}
				class="bg-accent hover:bg-muted focus-visible:ring-ring/50 flex min-w-0 items-center gap-3 overflow-hidden rounded-lg pr-3 transition-colors duration-200 outline-none focus-visible:ring-3"
			>
				<Artwork src={playlist.image} class="size-14 rounded-none" />
				<span class="truncate text-sm font-medium">{playlist.name}</span>
			</a>
		{/each}
	</div>
{/if}

{#if preferences.values.showMixes && spotifyData.mixesError}
	<div class="text-muted-foreground mt-8 flex items-center gap-4 text-sm">
		<p role="status">Couldn’t load Daily Mixes. {spotifyData.mixesError}</p>
		<Button variant="secondary" size="sm" class="rounded-full" onclick={() => spotifyData.refresh()}>Retry</Button>
	</div>
{/if}

{#if preferences.values.showMixes && (spotifyData.dailyMixes.length || spotifyData.loading)}
	<section class="mt-10">
		<h2 class="mb-4 text-xl font-semibold tracking-tight">Made for you</h2>
		<div class="{grid} gap-4">
			{#each spotifyData.dailyMixes as playlist (playlist.uri)}
				<PlaylistCard {playlist} />
			{:else}
				{#each { length: 6 }, i (i)}<Skeleton class="aspect-square rounded-xl" />{/each}
			{/each}
		</div>
	</section>
{/if}

<section class="mt-10">
	<h2 class="mb-4 text-xl font-semibold tracking-tight">Recently played</h2>
	{#if recent.length}
		<div class="{grid} -mx-3 gap-1">
			{#each recent as track (track.uri)}
				<TrackCard {track} />
			{/each}
		</div>
	{:else}
		<p class="text-muted-foreground text-sm">
			{#if player.signedIn}
				Search for a song and play it. It’ll show up here.
			{:else}
				Sign in to Spotify at the top right to get started.
			{/if}
		</p>
	{/if}
</section>
