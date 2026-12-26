<script lang="ts">
	import { page } from "$app/state";
	import { podcast } from "$lib/api";
	import DetailPage from "$lib/components/DetailPage.svelte";
	import PodcastView from "$lib/components/PodcastView.svelte";

	const uri = $derived(page.url.searchParams.get("uri") ?? "");
</script>

<DetailPage {uri} name="podcast" load={podcast}>
	{#snippet children(show)}{#key show.uri}<PodcastView {show} />{/key}{/snippet}
</DetailPage>
