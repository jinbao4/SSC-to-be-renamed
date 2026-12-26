<script lang="ts">
	import type { Track } from "$lib/types";

	/** A song's artists. Each opens its page once Spotify's data includes who they are. */
	let { track }: { track: Pick<Track, "artist" | "artists"> } = $props();
</script>

{#if track.artists?.length && (!track.artist || track.artists.map((a) => a.name).join(", ") === track.artist)}
	{#each track.artists as artist, i (artist.uri)}{i ? ", " : ""}<a
			href={`/artist?uri=${encodeURIComponent(artist.uri)}`}
			class="hover:text-foreground focus-visible:text-foreground pointer-events-auto relative outline-none hover:underline focus-visible:underline">{artist.name}</a
		>{/each}
{:else}
	{track.artist}
{/if}
