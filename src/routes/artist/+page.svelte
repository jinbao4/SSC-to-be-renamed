<script lang="ts">
	import { page } from "$app/state";
	import { artist } from "$lib/api";
	import ArtistView from "$lib/components/ArtistView.svelte";
	import DetailPage from "$lib/components/DetailPage.svelte";

	const uri = $derived(page.url.searchParams.get("uri") ?? "");
</script>

<DetailPage {uri} name="artist" load={artist} round>
	{#snippet children(detail)}<ArtistView {detail} />{/snippet}
</DetailPage>
