<script lang="ts">
	import { searchPodcasts, errorText } from "$lib/api";
	import Artwork from "$lib/components/Artwork.svelte";
	import { Button } from "$lib/components/ui/button";
	import type { Podcast } from "$lib/types";

	let { query }: { query: string } = $props();
	let results = $state.raw<Podcast[] | null>(null);
	let error = $state("");
	let attempt = $state(0);

	$effect(() => {
		const term = query;
		attempt;
		results = null;
		error = "";
		if (!term) return;
		let active = true;
		const timer = setTimeout(() => {
			void searchPodcasts(term).then(
				(shows) => { if (active) results = shows; },
				(e) => { if (active) error = errorText(e); },
			);
		}, 250);
		return () => { active = false; clearTimeout(timer); };
	});
</script>

{#if !query}
	<p class="text-muted-foreground mt-6 text-sm">Search for a podcast in the bar above.</p>
{:else if error}
	<p role="alert" class="mt-6 text-sm">{error}</p>
	<Button class="mt-3" variant="secondary" onclick={() => attempt++}>Retry</Button>
{:else if !results}
	<p role="status" class="text-muted-foreground mt-6 text-sm">Searching podcasts…</p>
{:else if !results.length}
	<p class="text-muted-foreground mt-6 text-sm">No podcasts found.</p>
{:else}
	<div class="mt-5 grid grid-cols-[repeat(auto-fill,minmax(10rem,1fr))]">
		{#each results as show (show.uri)}
			<a class="hover:bg-accent flex min-w-0 flex-col gap-2 rounded-xl p-3" href={`/podcast?uri=${encodeURIComponent(show.uri)}`}>
				<Artwork src={show.image} class="w-full rounded-xl" />
				<span class="line-clamp-2 text-sm font-semibold">{show.name}</span>
				<span class="text-muted-foreground truncate text-xs">{show.publisher}</span>
			</a>
		{/each}
	</div>
{/if}
