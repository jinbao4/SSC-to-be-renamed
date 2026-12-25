<script lang="ts">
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
		if (!q) {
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

{#if !player.signedIn}
	<p class="text-muted-foreground mt-6 text-sm">Sign in to Spotify to search.</p>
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
				<button
					class="hover:bg-accent focus-visible:ring-ring/50 flex min-w-0 flex-1 items-center gap-3 rounded-lg p-2 text-left text-sm transition-colors duration-200 outline-none focus-visible:ring-3"
					{@attach prepareTrack(track)}
					onclick={() => playTrack(track)}
				>
					<Artwork src={track.artwork} class="size-11" />
					<span class="min-w-0 flex-1">
						<span class="block truncate font-medium {player.now?.track.uri === track.uri ? 'text-primary' : ''}">
							{track.title}
						</span>
						<span class="text-muted-foreground block truncate">{#if track.explicit}<ExplicitBadge />{/if}{track.artist}{track.album ? ` · ${track.album}` : ""}</span>
					</span>
					<span class="text-muted-foreground tabular-nums">{formatTime(track.durationMs)}</span>
				</button>
				<QueueActions {track} />
			</li>
		{/each}
	</ul>
{/if}
