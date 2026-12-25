<script lang="ts">
	import { errorText, search } from "$lib/api";
	import { Button } from "$lib/components/ui/button";
	import { Input } from "$lib/components/ui/input";
	import { formatTime } from "$lib/lrc";
	import { player } from "$lib/player.svelte";
	import type { Track } from "$lib/types";

	let query = $state("");
	let results = $state<Track[] | null>(null);
	let error = $state<string | null>(null);
	let loading = $state(false);

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (!query.trim()) return;
		loading = true;
		error = null;
		try {
			results = await search(query.trim());
		} catch (e) {
			results = null;
			error = errorText(e);
		} finally {
			loading = false;
		}
	}
</script>

<h1 class="text-2xl font-semibold">Search</h1>
<form class="mt-4 flex max-w-xl gap-2" onsubmit={submit}>
	<Input bind:value={query} placeholder="Song or artist" aria-label="Search" />
	<Button type="submit" disabled={loading}>Search</Button>
</form>

{#if error}
	<p role="alert" class="text-destructive mt-4 text-sm">{error}</p>
{:else if results?.length === 0}
	<p class="text-muted-foreground mt-4 text-sm">No songs found.</p>
{:else if results}
	<ul class="mt-6">
		{#each results as track (track.uri)}
			<li>
				<button class="hover:bg-muted flex w-full items-center gap-3 rounded-md p-2 text-left text-sm"
					onclick={() => player.play(track.uri)}>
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
