<script lang="ts">
	import ExplicitBadge from "$lib/components/ExplicitBadge.svelte";
	import { goto } from "$app/navigation";
	import { untrack } from "svelte";
	import { X } from "@lucide/svelte";
	import { errorText, getLyrics } from "$lib/api";
	import Ambience from "$lib/components/Ambience.svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import { activeLine, parseLrc } from "$lib/lrc";
	import { player } from "$lib/player.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { ui } from "$lib/ui.svelte";
	import type { Lyrics } from "$lib/types";

	const track = $derived(player.now?.track);
	const uri = $derived(track?.uri);
	const playlist = $derived(
		[...spotifyData.library, ...spotifyData.dailyMixes].find((p) => p.uri === player.playlistUri),
	);

	let lyrics = $state<Lyrics | null>(null);
	let error = $state<string | null>(null);
	let loading = $state(false);
	let list = $state<HTMLElement>();

	const lines = $derived(lyrics?.synced ? parseLrc(lyrics.synced) : []);
	const active = $derived(activeLine(lines, player.positionMs));

	// Load lyrics once per song; ignore a response for a song that has changed.
	$effect(() => {
		const current = uri ? untrack(() => player.now?.track) : undefined;
		lyrics = null;
		error = null;
		loading = !!current;
		if (!current) return;
		let live = true;
		getLyrics(current)
			.then((found) => live && (lyrics = found))
			.catch((e) => live && (error = errorText(e)))
			.finally(() => live && (loading = false));
		return () => (live = false);
	});

	$effect(() => {
		const line = list?.children[active];
		// Scrolls only the lyrics; scrollIntoView would move the whole panel too.
		if (list && line instanceof HTMLElement) {
			list.scrollTo({ top: line.offsetTop - list.clientHeight / 3, behavior: "smooth" });
		}
	});
</script>

<aside class="bg-background [--muted-foreground:color-mix(in_oklab,var(--foreground)_80%,transparent)] relative isolate flex w-80 shrink-0 flex-col overflow-hidden rounded-xl">
	<Ambience />
	<div class="flex h-14 shrink-0 items-center justify-between pr-2 pl-4">
		<p class="truncate text-sm font-semibold">{playlist?.name ?? "Now playing"}</p>
		<IconButton label="Close" onclick={() => (ui.nowPlayingOpen = false)}><X /></IconButton>
	</div>

	<div class="min-h-0 flex-1 overflow-y-auto px-4 pb-4 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
		{#if track}
			<Artwork src={track.artwork} class="w-full rounded-lg" />

			<div class="mt-4">
				<p class="text-xl font-semibold tracking-tight">{track.title}</p>
				<p class="text-muted-foreground">{#if track.explicit}<ExplicitBadge />{/if}{track.artist}</p>
				<button
					class="text-muted-foreground hover:text-foreground mt-2 text-xs font-medium hover:underline"
					onclick={() => {
						if (!track) return;
						ui.query = [track.title, track.artist.split(", ")[0]].join(" ").trim();
						void goto("/search");
					}}
				>Find other versions</button>
			</div>

			<div class="bg-foreground/5 mt-5 rounded-lg p-4">
				<p class="mb-3 text-sm font-semibold">Lyrics</p>
				{#if loading}
					<p class="text-muted-foreground text-sm">Loading…</p>
				{:else if lines.length}
					<div
						bind:this={list}
						class="relative flex max-h-72 flex-col gap-3 overflow-y-auto pb-24 [mask-image:linear-gradient(#000_60%,transparent)] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
					>
						{#each lines as line, i (i)}
							<p
								class="text-2xl leading-tight font-bold tracking-tight transition-colors duration-300 {i === active
									? 'text-foreground'
									: 'text-foreground/50'}"
							>
								{line.text || "♪"}
							</p>
						{/each}
					</div>
				{:else if lyrics?.plain}
					<p class="text-foreground/70 text-sm whitespace-pre-wrap">{lyrics.plain}</p>
				{:else}
					<p class="text-muted-foreground text-sm">Lyrics not available for this track.</p>
				{/if}
			</div>
		{:else}
			<p class="text-muted-foreground mt-10 text-center text-sm">Nothing playing.</p>
		{/if}
	</div>
</aside>
