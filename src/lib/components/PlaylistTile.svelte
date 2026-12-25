<script lang="ts">
	import Artwork from "$lib/components/Artwork.svelte";
	import type { Playlist } from "$lib/types";

	let { playlist, subtitle }: { playlist: Playlist; subtitle?: string } = $props();
</script>

<a
	href={`/playlist?uri=${encodeURIComponent(playlist.uri)}`}
	class="hover:bg-accent focus-visible:ring-ring/50 flex min-w-0 flex-col gap-3 rounded-xl p-3 transition-colors duration-200 outline-none focus-visible:ring-3"
>
	<Artwork src={playlist.image} class="w-full rounded-lg" />
	<span class="min-w-0">
		<span class="block truncate text-sm font-medium">{playlist.name}</span>
		{#if subtitle}<span class="text-muted-foreground mt-0.5 block truncate text-xs">{subtitle}</span>{/if}
	</span>
</a>
