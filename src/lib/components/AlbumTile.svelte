<script lang="ts">
	import Artwork from "$lib/components/Artwork.svelte";
	import type { Album } from "$lib/types";

	let { album }: { album: Album } = $props();
</script>

<a
	href={`/album?uri=${encodeURIComponent(album.uri)}`}
	class="hover:bg-accent focus-visible:ring-ring/50 flex min-w-0 flex-col gap-3 rounded-xl p-3 transition-colors duration-200 outline-none focus-visible:ring-3"
>
	<Artwork src={album.image} class="w-full rounded-lg" />
	<span class="min-w-0">
		<span class="block truncate text-sm font-medium">{album.name}</span>
		<span class="text-muted-foreground mt-0.5 block truncate text-xs">{[album.year, album.kind].filter(Boolean).join(" · ")}</span>
	</span>
</a>
