<script lang="ts">
	import { ChevronRight } from "@lucide/svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import PlaylistCard from "$lib/components/PlaylistCard.svelte";
	import PlaylistTile from "$lib/components/PlaylistTile.svelte";
	import SongCard from "$lib/components/SongCard.svelte";
	import RecentCard from "$lib/components/RecentCard.svelte";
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
		spotifyData.recentlyPlayed.length ? spotifyData.recentlyPlayed : recents.entries,
	);
	function playSong(index: number) {
		recents.source = null;
		void player.playList("", spotifyData.songs, index);
	}

	// How many covers fit on one line. Each is at least 8.5rem wide, 0.25rem apart.
	let width = $state(0);
	const fits = $derived(Math.max(1, Math.floor((width + 4) / 140)));
</script>

<div bind:clientWidth={width} class="-mx-3"></div>

<h1 class="text-3xl font-bold tracking-tight">{greeting}</h1>

{#if spotifyData.library.length}
	<div class="mt-6 grid grid-cols-2 gap-2 @2xl:grid-cols-4">
		{#each spotifyData.library.slice(0, 8) as playlist (playlist.uri)}
			<a
				href={`/playlist?uri=${encodeURIComponent(playlist.uri)}`}
				data-card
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
		<Button variant="secondary" size="sm" onclick={() => spotifyData.refresh()}>Retry</Button>
	</div>
{/if}

{#if preferences.values.showMixes && (spotifyData.dailyMixes.length || spotifyData.loading)}
	<section class="mt-10">
		<h2 class="mb-4 text-xl font-semibold tracking-tight">Made for you</h2>
		<div class="grid grid-cols-3 gap-4 @2xl:grid-cols-6">
			{#each spotifyData.dailyMixes as playlist (playlist.uri)}
				<PlaylistCard {playlist} />
			{:else}
				{#each { length: 6 }, i (i)}<Skeleton class="aspect-square rounded-xl" />{/each}
			{/each}
		</div>
	</section>
{/if}

{#if preferences.values.showMixes && spotifyData.songs.length}
	<section class="mt-10">
		<h2 class="mb-4 text-xl font-semibold tracking-tight">Songs for you</h2>
		<div class="grid grid-cols-1 gap-2 @lg:grid-cols-2 @3xl:grid-cols-3 @6xl:grid-cols-4">
			{#each spotifyData.songs as track, i (track.uri)}
				<SongCard {track} onclick={() => playSong(i)} />
			{/each}
		</div>
	</section>
{/if}

<section class="mt-10">
	{#if recent.length}
		<h2 class="mb-1 text-xl font-semibold tracking-tight">
			<a href="/recent" class="group focus-visible:ring-ring/50 inline-flex items-center gap-1 rounded-md outline-none focus-visible:ring-3">
				Recently played
				<ChevronRight class="text-muted-foreground group-hover:text-foreground size-5 transition duration-200 group-hover:translate-x-0.5" />
			</a>
		</h2>
		<div class="-mx-3 grid grid-cols-[repeat(auto-fill,minmax(8.5rem,1fr))] gap-1">
			{#each recent.slice(0, fits) as entry (entry.uri)}
				<RecentCard {entry} />
			{/each}
		</div>
	{:else}
		<h2 class="mb-4 text-xl font-semibold tracking-tight">Recently played</h2>
		<p class="text-muted-foreground text-sm">
			{#if player.signedIn}
				Search for a song and play it. It’ll show up here.
			{:else}
				Sign in to Spotify at the top right to get started.
			{/if}
		</p>
	{/if}
</section>

{#if spotifyData.library.length > 8}
	<section class="mt-10">
		<h2 class="mb-1 text-xl font-semibold tracking-tight">More of your playlists</h2>
		<div class="-mx-3 grid grid-cols-[repeat(auto-fill,minmax(8.5rem,1fr))] gap-1">
			{#each spotifyData.library.slice(8, 8 + fits * 2) as playlist (playlist.uri)}
				<PlaylistTile {playlist} />
			{/each}
		</div>
	</section>
{/if}
