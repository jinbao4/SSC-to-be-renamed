<script lang="ts">
	import ExternalLink from "@lucide/svelte/icons/external-link";
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import { onMount } from "svelte";
	import { toast } from "svelte-sonner";
	import { errorText, openEpisode, podcastEpisodes } from "$lib/api";
	import Artwork from "$lib/components/Artwork.svelte";
	import DetailHeader from "$lib/components/DetailHeader.svelte";
	import QueueActions from "$lib/components/QueueActions.svelte";
	import { Button } from "$lib/components/ui/button";
	import { player } from "$lib/player.svelte";
	import type { Episode, Podcast, Track } from "$lib/types";

	let { show }: { show: Podcast } = $props();
	let episodes = $state.raw<Episode[]>([]);
	let total = $state<number | null>(null);
	let next = $state<number | null>(0);
	let loading = $state(false);
	let error = $state("");
	const tracks = $derived(episodes.map((episode): Track => ({
		uri: episode.uri, title: episode.name, artist: show.publisher, album: show.name,
		durationMs: episode.durationMs, artwork: episode.image ?? show.image,
	})));

	async function more() {
		if (loading || next === null) return;
		loading = true;
		error = "";
		try {
			const page = await podcastEpisodes(show.uri, next);
			const seen = new Set(episodes.map((e) => e.uri));
			const fresh = page.episodes.filter((e) => !seen.has(e.uri));
			if (!fresh.length && page.episodes.length && page.nextOffset !== null) {
				throw new Error("Spotify returned the same episodes again.");
			}
			episodes = [...episodes, ...fresh];
			total = page.total ?? total;
			next = page.nextOffset;
		} catch (e) {
			error = errorText(e);
		} finally {
			loading = false;
		}
	}

	onMount(() => { void more(); });

	function play(index: number) {
		if (player.now?.track.uri === tracks[index].uri) player.send({ action: "toggle" });
		else void player.playList(show.uri, tracks, index);
	}
</script>

<DetailHeader image={show.image} kind="Podcast" title={show.name}>
	<p class="text-sm font-medium">{show.publisher}</p>
	{#if show.description}<p class="text-foreground/80 mt-2 line-clamp-3 text-sm">{show.description}</p>{/if}
</DetailHeader>

<h2 class="mt-6 text-xl font-semibold">Episodes{total !== null ? ` · ${total.toLocaleString()}` : ""}</h2>
<p class="text-muted-foreground mt-1 mb-4 text-sm">Marble plays public audio from the publisher. For other episodes, use Open in Spotify.</p>
<ol>
	{#each episodes as ep, i (ep.uri)}
		<li class="hover:bg-accent flex items-center gap-1 rounded-xl p-2">
			<button class="group flex min-w-0 flex-1 items-center gap-3 text-left" onclick={() => play(i)}
				aria-label={`${player.now?.track.uri === ep.uri && (player.now.playing || player.buffering) ? "Pause" : "Play"} ${ep.name}`}>
				<Artwork src={ep.image ?? show.image} class="size-14 rounded-lg" />
				<span class="min-w-0 flex-1">
					<span class="line-clamp-2 text-sm font-medium {player.now?.track.uri === ep.uri ? 'text-primary' : ''}">{ep.name}</span>
					<span class="text-muted-foreground mt-1 block text-xs">
						{[ep.released, ep.durationMs ? `${Math.ceil(ep.durationMs / 60000)} min` : ""].filter(Boolean).join(" · ")}
					</span>
				</span>
				{#if player.now?.track.uri === ep.uri && (player.now.playing || player.buffering)}
					<Pause class="text-primary size-4 fill-current" />
				{:else}
					<Play class="text-muted-foreground group-hover:text-foreground size-4 fill-current" />
				{/if}
			</button>
			<button class="text-muted-foreground hover:text-foreground grid size-8 place-items-center rounded-lg"
				title="Open in Spotify" aria-label={`Open ${ep.name} in Spotify`}
				onclick={() => openEpisode(ep.uri).catch((e) => toast.error(errorText(e)))}>
				<ExternalLink class="size-4" />
			</button>
			<QueueActions track={tracks[i]} />
		</li>
	{/each}
</ol>
{#if error}<p role="alert" class="mt-4 text-sm">{error}</p>{/if}
{#if loading}
	<p role="status" class="text-muted-foreground my-4 text-sm">Loading episodes…</p>
{:else if next !== null}
	<Button variant="secondary" class="my-4" onclick={more}>{error ? "Retry" : "Load more episodes"}</Button>
{:else if !episodes.length}
	<p class="text-muted-foreground mt-4 text-sm">No episodes available.</p>
{/if}
