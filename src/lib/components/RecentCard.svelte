<script lang="ts">
	import PlaylistTile from "$lib/components/PlaylistTile.svelte";
	import TrackCard from "$lib/components/TrackCard.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import type { Playlist, Track } from "$lib/types";

	let { entry }: { entry: Track | Playlist } = $props();
</script>

{#if "name" in entry}
	<PlaylistTile
		playlist={entry}
		subtitle={spotifyData.dailyMixes.some((mix) => mix.uri === entry.uri) ? "Made for you" : "Playlist"}
	/>
{:else}
	<TrackCard track={entry} />
{/if}
