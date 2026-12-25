<script lang="ts">
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import DetailHeader from "$lib/components/DetailHeader.svelte";
	import PlayAll from "$lib/components/PlayAll.svelte";
	import TrackRows from "$lib/components/TrackRows.svelte";
	import { TrackSet } from "$lib/trackSet.svelte";
	import type { AlbumDetail } from "$lib/types";

	let { detail }: { detail: AlbumDetail } = $props();

	const album = $derived(detail.album);
	const set = new TrackSet(() => ({ uri: detail.album.uri, tracks: detail.tracks }));
	const minutes = $derived(Math.round(detail.tracks.reduce((sum, t) => sum + t.durationMs, 0) / 60000));
	const facts = $derived([
		album.year,
		`${detail.tracks.length} ${detail.tracks.length === 1 ? "song" : "songs"}`,
		minutes >= 60 ? `${Math.floor(minutes / 60)} hr ${minutes % 60} min` : `${Math.max(1, minutes)} min`,
	].filter(Boolean));
</script>

<DetailHeader image={album.image} kind={album.kind} title={album.name}>
	<p class="text-sm">
		<span class="font-medium"><ArtistLinks track={{ artist: "", artists: album.artists }} /></span>
		<span class="text-foreground/75">{album.artists.length ? " · " : ""}{facts.join(" · ")}</span>
	</p>
</DetailHeader>

{#if detail.tracks.length}
	<PlayAll {set} name={album.name} />
	<TrackRows {set} album />
{:else}
	<p class="text-muted-foreground mt-6">No playable songs on this {album.kind.toLowerCase()}.</p>
{/if}
