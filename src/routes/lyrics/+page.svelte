<script lang="ts">
	import { errorText, getLyrics } from "$lib/api";
	import { activeLine, parseLrc } from "$lib/lrc";
	import { player } from "$lib/player.svelte";
	import type { Lyrics } from "$lib/types";
	import { untrack } from "svelte";

	let lyrics = $state<Lyrics | null>(null);
	let error = $state<string | null>(null);
	let loading = $state(false);
	let list = $state<HTMLElement>();

	const uri = $derived(player.now?.track.uri);
	const lines = $derived(lyrics?.synced ? parseLrc(lyrics.synced) : []);
	const active = $derived(activeLine(lines, player.positionMs));

	// Load once per song, and ignore an answer for a song that has since changed.
	$effect(() => {
		const track = uri ? untrack(() => player.now?.track) : undefined;
		lyrics = null;
		error = null;
		loading = !!track;
		if (!track) return;
		let current = true;
		getLyrics(track)
			.then((found) => current && (lyrics = found))
			.catch((e) => current && (error = errorText(e)))
			.finally(() => current && (loading = false));
		return () => (current = false);
	});

	$effect(() => {
		list?.children[active]?.scrollIntoView({ behavior: "smooth", block: "center" });
	});
</script>

<h1 class="sr-only">Lyrics</h1>
{#if !uri}
	<p class="text-muted-foreground">Play a song to see its lyrics.</p>
{:else if error}
	<p role="alert" class="text-destructive text-sm">{error}</p>
{:else if loading}
	<p class="text-muted-foreground">Loading lyrics…</p>
{:else if lines.length}
	<div bind:this={list} class="mx-auto flex max-w-3xl flex-col gap-5 py-[20vh] text-3xl font-bold tracking-tight">
		{#each lines as line, i (i)}
			<button class="hover:text-foreground focus-visible:ring-ring/50 rounded-md text-left transition-colors duration-300 outline-none focus-visible:ring-3 {i === active ? '' : 'text-muted-foreground/60'}"
				onclick={() => player.send({ action: "seek", value: line.timeMs })}>{line.text || "♪"}</button>
		{/each}
	</div>
{:else if lyrics?.plain}
	<p class="text-lg leading-relaxed whitespace-pre-line">{lyrics.plain}</p>
{:else}
	<p class="text-muted-foreground">No lyrics for this song.</p>
{/if}
