<script lang="ts">
	import { ListMusic, Pause, Play, X } from "@lucide/svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import ExplicitBadge from "$lib/components/ExplicitBadge.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import QueueActions from "$lib/components/QueueActions.svelte";
	import { Button } from "$lib/components/ui/button";
	import { formatTime } from "$lib/lrc";
	import { player } from "$lib/player.svelte";
	import { ui } from "$lib/ui.svelte";
	import type { Track } from "$lib/types";

	const queue = $derived(player.queue);
	const current = $derived(queue.current?.track);
	const active = $derived(player.now?.playing || player.buffering || player.autoResume);
	const duration = $derived.by(() => {
		let ms = 0;
		for (let i = queue.cursor + 1; i < queue.items.length; i++) ms += queue.items[i].track.durationMs;
		const minutes = Math.round(ms / 60_000);
		return minutes >= 60 ? `${Math.floor(minutes / 60)} h ${minutes % 60} min` : minutes ? `${minutes} min` : "";
	});
	let limit = $state(40);
	let list = $state<HTMLOListElement>();
	const upcoming = $derived(queue.items.slice(queue.cursor + 1, queue.cursor + 1 + limit)
		.map((item, i) => ({ item, at: queue.cursor + 1 + i })));
	const selected = $derived(queue.current?.id);
	$effect(() => {
		if (selected) {
			limit = 40;
			list?.scrollTo(0, 0);
		}
	});

	function move(event: KeyboardEvent, at: number) {
		if (!event.altKey || !["ArrowUp", "ArrowDown"].includes(event.key)) return;
		event.preventDefault();
		const to = at + (event.key === "ArrowUp" ? -1 : 1);
		if (to > queue.cursor + limit) limit += 40;
		player.moveQueued(at, to);
	}
</script>

{#snippet label(track: Track)}
	<span class="min-w-0 flex-1">
		<span class="block truncate text-sm font-medium">{track.title}</span>
		<span class="text-muted-foreground block truncate text-xs">{#if track.explicit}<ExplicitBadge />{/if}{track.artist}</span>
	</span>
{/snippet}

<aside id="play-queue" aria-label="Play queue" data-part="now-playing" class="bg-background flex w-80 shrink-0 flex-col overflow-hidden rounded-(--panel-radius)">
	<div class="flex h-14 shrink-0 items-center justify-between pr-2 pl-4">
		<h2 class="flex items-center gap-2 text-sm font-semibold"><ListMusic class="size-4" />Queue</h2>
		<IconButton label="Close queue" onclick={() => ui.queueOpen = false}><X /></IconButton>
	</div>
	{#if current}
		<div class="px-4">
			<h3 class="text-muted-foreground mb-2 text-xs font-medium">
				{player.parked ? "Ready to play" : player.retrySeconds ? "Waiting for Spotify" : active ? "Now playing" : "Paused"}
			</h3>
			<button class="bg-accent hover:bg-muted focus-visible:ring-ring/50 flex w-full items-center gap-3 rounded-lg p-2 pr-3 text-left outline-none focus-visible:ring-3"
				aria-label={`${active ? "Pause" : "Play"} ${current.title}`} onclick={() => player.send({ action: "toggle" })}>
				<Artwork src={current.artwork} class="size-12" />
				{@render label(current)}
				{#if active}<Pause class="text-primary size-4 fill-current" />{:else}<Play class="text-primary size-4 fill-current" />{/if}
			</button>
			<div class="mt-5 mb-2 flex items-center justify-between gap-2">
				<h3 class="min-w-0 truncate text-sm font-semibold">Up next{#if queue.remaining} · {queue.remaining}{/if}
					{#if duration}<span class="text-muted-foreground font-normal"> · {duration}</span>{/if}
				</h3>
				{#if queue.remaining}
					<button class="text-muted-foreground hover:text-foreground rounded-md px-1 py-1 text-xs font-medium hover:underline" onclick={() => player.clearUpcoming()}>Clear</button>
				{:else if player.canUndoClear}
					<button class="text-primary rounded-md px-1 py-1 text-xs font-medium hover:underline" onclick={() => player.undoClear()}>Undo</button>
				{/if}
			</div>
		</div>
		{#if upcoming.length}
			<ol bind:this={list} aria-label="Up next" class="min-h-0 flex-1 overflow-y-auto px-2 pb-4">
				{#each upcoming as { item, at } (item.id)}
					<li class="hover:bg-accent focus-within:bg-accent flex items-center gap-1 rounded-lg pr-1">
						<button
							class="group focus-visible:ring-ring/50 flex min-w-0 flex-1 items-center gap-2.5 rounded-lg p-2 text-left outline-none focus-visible:ring-3"
							aria-label={`Play ${item.track.title} by ${item.track.artist}`}
							aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
							onkeydown={(event) => move(event, at)}
							onclick={() => player.jumpTo(at)}
						>
							<span class="relative shrink-0">
								<Artwork src={item.track.artwork} class="size-10" />
								<span class="absolute inset-0 hidden place-items-center rounded-md bg-black/50 text-white group-hover:grid group-focus-visible:grid"><Play class="size-4 fill-current" /></span>
							</span>
							{@render label(item.track)}
							{#if item.track.durationMs}<span class="text-muted-foreground text-xs tabular-nums">{formatTime(item.track.durationMs)}</span>{/if}
						</button>
						<QueueActions track={item.track} {at} />
					</li>
				{/each}
				{#if upcoming.length < queue.remaining}
					<li class="pt-2 text-center"><Button variant="secondary" size="sm" onclick={() => limit += 40}>Show more</Button></li>
				{/if}
			</ol>
		{:else}
			<p class="text-muted-foreground px-4 text-sm">{player.repeat ? "The queue will repeat." : "Choose Add to queue from a song’s menu."}</p>
		{/if}
	{:else}
		<div class="m-auto flex flex-col items-center gap-3 px-8 pb-14 text-center">
			<ListMusic class="text-muted-foreground size-9" />
			<h3 class="font-semibold">Your queue is empty</h3>
			<p class="text-muted-foreground text-sm">Play a song or choose Add to queue from its menu.</p>
			<Button href="/search" variant="secondary" onclick={() => ui.queueOpen = false}>Search songs</Button>
		</div>
	{/if}
</aside>
