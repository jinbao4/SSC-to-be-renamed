<script lang="ts">
	import { errorText, search } from "$lib/api";
	import { Input } from "$lib/components/ui/input";
	import { formatTime } from "$lib/lrc";
	import { player } from "$lib/player.svelte";
	import type { Track } from "$lib/types";

	let query = $state("");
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
				if (mine === seq) results = r;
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

<div class="mt-4 max-w-xl">
	<Input bind:value={query} placeholder="What do you want to listen to?" aria-label="Search" />
</div>

{#if !player.signedIn}
	<p class="text-muted-foreground mt-6 text-sm">Sign in to Spotify to search.</p>
{:else if error}
	<p role="alert" class="text-destructive mt-6 text-sm">{error}</p>
{:else if query.trim() && loading && !results}
	<p class="text-muted-foreground mt-6 text-sm">Searching…</p>
{:else if results?.length === 0}
	<p class="text-muted-foreground mt-6 text-sm">No songs found.</p>
{:else if results}
	<ul class="mt-6 max-w-2xl">
		{#each results as track (track.uri)}
			<li>
				<button
					class="hover:bg-white/5 flex w-full items-center gap-3 rounded-md p-2 text-left text-sm"
					onclick={() => player.play(track)}
				>
					{#if track.artwork}
						<img src={track.artwork} alt="" class="size-10 rounded" />
					{/if}
					<span class="min-w-0 flex-1">
						<span class="block truncate font-medium">{track.title}</span>
						<span class="text-muted-foreground block truncate">{track.artist}</span>
					</span>
					<span class="text-muted-foreground tabular-nums">{formatTime(track.durationMs)}</span>
				</button>
			</li>
		{/each}
	</ul>
{/if}
