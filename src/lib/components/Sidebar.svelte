<script lang="ts">
	import QueueActions from "$lib/components/QueueActions.svelte";
	import { page } from "$app/state";
	import Library from "@lucide/svelte/icons/library";
	import Trash2 from "@lucide/svelte/icons/trash-2";
	import FolderOpen from "@lucide/svelte/icons/folder-open";
	import { playTrack, prepareTrack } from "$lib/actions";
	import Artwork from "$lib/components/Artwork.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { localFiles } from "$lib/localFiles.svelte";
	import { player } from "$lib/player.svelte";
	import { preferences } from "$lib/preferences.svelte";
	import { recents } from "$lib/recents.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";

	const row =
		"hover:bg-accent aria-[current=page]:bg-muted focus-visible:ring-ring/50 flex w-full items-center gap-3 rounded-lg p-2 text-left transition-colors duration-200 outline-none focus-visible:ring-3";
	const openUri = $derived(page.url.pathname === "/playlist" ? page.url.searchParams.get("uri") : null);
	// Slim is a strip of covers; compact is a list of names. Slim wins.
	const slim = $derived(preferences.values.slimLibrary);
	const compact = $derived(preferences.values.compactLibrary && !slim);
</script>

{#snippet item(image: string | null, title: string, subtitle: string, active: boolean)}
	{#if !compact}<Artwork src={image} class="size-11" />{/if}
	<span class={slim ? "sr-only" : "min-w-0"}>
		<span class="block truncate text-sm font-medium {active ? 'text-primary' : ''}">{title}</span>
		{#if !compact}<span class="text-muted-foreground block truncate text-xs">{subtitle}</span>{/if}
	</span>
{/snippet}

<nav aria-label="Your Library" data-part="library" class="bg-background mr-(--gap) flex shrink-0 flex-col overflow-hidden rounded-(--panel-radius) transition-[width] duration-200 {slim ? 'w-19' : 'w-60'}">
	<div class="flex h-14 shrink-0 items-center {slim ? 'justify-center' : 'justify-between pr-2 pl-4'}">
		<h2 class="flex items-center gap-2.5 text-sm font-semibold whitespace-nowrap">
			<Library class="text-muted-foreground size-5" /><span class={slim ? "sr-only" : ""}>Your Library</span>
		</h2>
		{#if !slim && !spotifyData.library.length && recents.items.length}
			<IconButton label="Clear library" onclick={() => recents.clear()}><Trash2 /></IconButton>
		{/if}
	</div>

	<div class="relative min-h-0 flex-1 overflow-x-hidden overflow-y-auto px-2 pb-2">
		{#if preferences.values.showLocalFiles}
			<label title="Add local files" class="{row} {slim ? 'justify-center' : ''} relative cursor-pointer text-sm font-medium focus-within:ring-2">
				<FolderOpen class="size-5 shrink-0" /><span class={slim ? "sr-only" : ""}>Add local files</span>
				<input type="file" accept="audio/*" multiple class="sr-only" onchange={(event) => {
					const input = event.currentTarget;
					if (input.files) localFiles.add(input.files);
					input.value = "";
				}} />
			</label>
			{#each localFiles.tracks as track, i (track.uri)}
				<div class="flex min-w-0 items-center">
				<button class="{row} min-w-0" title={track.title} onclick={() => {
					void player.playList("local", [...localFiles.tracks], i);
				}}>
					{@render item(null, track.title, track.artist, player.now?.track.uri === track.uri)}
				</button>
				{#if !slim}<QueueActions {track} />{/if}
				</div>
			{/each}
		{/if}
		{#if spotifyData.libraryError && !slim}
			<div role="status" class="text-muted-foreground p-2 text-sm">
				<p>{spotifyData.libraryError}</p>
				<Button variant="secondary" size="sm" class="mt-2" onclick={() => spotifyData.refresh()}>
					Retry
				</Button>
			</div>
		{/if}
		{#if spotifyData.library.length}
			{#each spotifyData.library as pl (pl.uri)}
				<a
					href={`/playlist?uri=${encodeURIComponent(pl.uri)}`}
					aria-current={openUri === pl.uri ? "page" : undefined}
					title={pl.name}
					class={row}
				>
					{@render item(pl.image, pl.name, "Playlist", player.playlistUri === pl.uri)}
				</a>
			{/each}
		{:else if spotifyData.loading}
			{#each { length: 7 }, i (i)}
				<div class="flex items-center gap-3 p-2">
					<Skeleton class="size-11 shrink-0" />
					<div class="flex-1 space-y-2 {slim ? 'hidden' : ''}"><Skeleton class="h-3 w-3/4" /><Skeleton class="h-2.5 w-1/2" /></div>
				</div>
			{/each}
		{:else if recents.items.length}
			{#each recents.items as track (track.uri)}
				<button class={row} title={track.title} {@attach prepareTrack(track)} onclick={() => playTrack(track)}>
					{@render item(track.artwork, track.title, track.artist, player.now?.track.uri === track.uri)}
				</button>
			{/each}
		{:else if !slim}
			<p class="text-muted-foreground p-2 text-sm">Songs you play show up here.</p>
		{/if}
	</div>
</nav>
