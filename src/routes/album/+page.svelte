<script lang="ts">
	import { page } from "$app/state";
	import { album } from "$lib/api";
	import AlbumView from "$lib/components/AlbumView.svelte";
	import DetailPage from "$lib/components/DetailPage.svelte";

	const uri = $derived(page.url.searchParams.get("uri") ?? "");
</script>

<DetailPage {uri} name="album" load={album}>
	{#snippet children(detail)}<AlbumView {detail} />{/snippet}
</DetailPage>
