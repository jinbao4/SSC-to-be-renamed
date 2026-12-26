<script lang="ts">
	import PodcastSearch from "$lib/components/PodcastSearch.svelte";
	import LikeButton from "$lib/components/LikeButton.svelte";
	import AlbumLink from "$lib/components/AlbumLink.svelte";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import QueueActions from "$lib/components/QueueActions.svelte";
	import ExplicitBadge from "$lib/components/ExplicitBadge.svelte";
	import { errorText, search } from "$lib/api";
	import { playTrack, prepareTrack } from "$lib/actions";
	import Artwork from "$lib/components/Artwork.svelte";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { formatTime } from "$lib/lrc";
	import { preferences } from "$lib/preferences.svelte";
	import { player } from "$lib/player.svelte";
	import type { Track } from "$lib/types";
	import { ui } from "$lib/ui.svelte";

	// Typed in the top bar.
	const query = $derived(ui.query);
	let results = $state<Track[] | null>(null);
	let error = $state<string | null>(null);
	let loading = $state(false);

	// Guards against an older, slower response overwriting a newer one.
	let seq = 0;
	let timer: ReturnType<typeof setTimeout> | undefined;

	function run(q: string) {
		const mine = ++seq;
		loading = true;
		error = null;
		search(q)
			.then((r) => {
				if (mine !== seq || q !== query.trim()) return;
				results = preferences.values.hideExplicitSearch ? r.filter((track) => !track.explicit) : r;
			})
			.catch((e) => {
				if (mine !== seq) return;
				results = null;
				error = errorText(e);
			})
			.finally(() => {
				if (mine === seq) loading = false;
			});
	}

	// Search as the user types, 250ms after they pause.
	$effect(() => {
		const q = query.trim();
		clearTimeout(timer);
		if (!q || ui.podcastSearch || !player.signedIn) {
			seq++;
			results = null;
			error = null;
			loading = false;
			return;
		}
		timer = setTimeout(() => run(q), 250);
		return () => clearTimeout(timer);
	});
</script>

<h1 class="text-3xl font-bold tracking-tight">Search</h1>

<div class="mt-4 flex gap-2" role="group" aria-label="Search type">
	{#each ["Songs", "Podcasts"] as kind}
		<button
			class="bg-accent aria-pressed:bg-foreground aria-pressed:text-background hover:bg-muted rounded-lg px-4 py-1.5 text-sm font-medium"
			aria-pressed={ui.podcastSearch === (kind === "Podcasts")}
			onclick={() => ui.podcastSearch = kind === "Podcasts"}>{kind}</button>
	{/each}
</div>

{#if !player.signedIn}
	<p class="text-muted-foreground mt-6 text-sm">Sign in to Spotify to search.</p>
{:else if ui.podcastSearch}
	<PodcastSearch query={query.trim()} />
{:else if error}
	<p role="alert" class="text-destructive mt-6 text-sm">{error}</p>
{:else if !query.trim()}
	<p class="text-muted-foreground mt-6 text-sm">Type a song or artist in the search bar above.</p>
{:else if !results}
	<div class="mt-6" role="status" aria-label="Searching">
		{#each { length: 8 }, i (i)}
			<div class="flex items-center gap-3 p-2">
				<Skeleton class="size-11" />
				<div class="flex-1 space-y-2"><Skeleton class="h-3 w-1/3" /><Skeleton class="h-2.5 w-1/5" /></div>
			</div>
		{/each}
	</div>
{:else if !results.length}
	<p class="text-muted-foreground mt-6 text-sm">No songs found.</p>
{:else}
	<ul class="-mx-2 mt-6 transition-opacity duration-200 {loading ? 'opacity-60' : ''}">
		{#each results as track (track.uri)}
			<li class="hover:bg-accent flex items-center rounded-lg pr-1">
				<div class="group relative flex min-w-0 flex-1 items-center gap-3 rounded-lg p-2 text-left text-sm">
					<button class="focus-visible:ring-ring/50 absolute inset-0 rounded-lg outline-none focus-visible:ring-3"
						aria-label={`Play ${track.title} by ${track.artist}${track.explicit ? ", explicit" : ""}`}
						{@attach prepareTrack(track)}
						onclick={() => playTrack(track)}></button>
					<Artwork src={track.artwork} class="pointer-events-none size-11" />
					<span class="pointer-events-none relative min-w-0 flex-1">
						<span class="block truncate font-medium {player.now?.track.uri === track.uri ? 'text-primary' : ''}">
							{track.title}
						</span>
						<span class="text-muted-foreground block truncate">{#if track.explicit}<ExplicitBadge />{/if}<ArtistLinks {track} />{#if track.album}{" · "}<AlbumLink {track} text={track.album} />{/if}</span>
					</span>
					<span class="text-muted-foreground pointer-events-none relative tabular-nums">{formatTime(track.durationMs)}</span>
				</div>
				<LikeButton {track} />
				<QueueActions {track} />
			</li>
		{/each}
	</ul>
{/if}
