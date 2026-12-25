<script lang="ts">
	import type { Track } from "$lib/types";

	/** Text that opens the song's album, once Spotify's data includes which one it is. */
	let { track, text }: { track: Track; text: string } = $props();
</script>

{#if track.albumUri}
	<a
		href={`/album?uri=${encodeURIComponent(track.albumUri)}`}
		class="pointer-events-auto relative outline-none hover:underline focus-visible:underline">{text}</a
	>
{:else}
	{text}
{/if}
