<script lang="ts">
	import Artwork from "$lib/components/Artwork.svelte";
	import type { Playlist } from "$lib/types";

	let { playlist }: { playlist: Playlist } = $props();
</script>

<a
	href={`/playlist?uri=${encodeURIComponent(playlist.uri)}`}
	title={playlist.name}
	aria-label={playlist.name}
	class="focus-visible:ring-ring/50 block rounded-xl transition duration-300 ease-out outline-none hover:scale-[1.03] focus-visible:ring-3 active:scale-100"
>
	<Artwork src={playlist.image} class="w-full rounded-xl" />
</a>
