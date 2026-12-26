<script lang="ts">
	import LikeButton from "$lib/components/LikeButton.svelte";
	import AlbumLink from "$lib/components/AlbumLink.svelte";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import QueueActions from "$lib/components/QueueActions.svelte";
	import ExplicitBadge from "$lib/components/ExplicitBadge.svelte";
	import { LIKED_URI } from "$lib/collection";
	import { likedSongs } from "$lib/likedSongs.svelte";
	import { page } from "$app/state";
	import Clock3 from "@lucide/svelte/icons/clock-3";
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import Volume2 from "@lucide/svelte/icons/volume-2";
	import { prepareTrack } from "$lib/actions";
	import { errorText, playlistTracks } from "$lib/api";
	import Artwork from "$lib/components/Artwork.svelte";
	import MoreRows from "$lib/components/MoreRows.svelte";
	import { Button } from "$lib/components/ui/button";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { formatTime } from "$lib/lrc";
	import { playlistCache } from "$lib/playlistCache";
	import { player } from "$lib/player.svelte";
	import type { Playlist, Track } from "$lib/types";

	const uri = $derived(page.url.searchParams.get("uri") ?? "");
	const collection = $derived(uri === LIKED_URI);
	let loaded = $state.raw<{ playlist: Playlist; tracks: Track[] } | undefined>();
	const detail = $derived(collection ? likedSongs.detail : loaded);
	const playlist = $derived(detail?.playlist);
	const tracks = $derived(detail?.tracks ?? []);
	const likedIndex = $derived(collection ? tracks.findIndex((track) => track.uri === player.now?.track.uri) : -1);
	const current = $derived(!!uri && player.playlistUri === uri && (!collection || likedIndex >= 0));
	const playing = $derived(current && (player.now?.playing || player.buffering || player.autoResume));
	const selectedIndex = $derived(!current ? -1 : collection
		? likedIndex
		: tracks[player.index]?.uri === player.now?.track.uri ? player.index : -1);
	let shown = $state(30);
	let error = $state("");
	let attempt = $state(0);

	$effect(() => {
		attempt;
		const known = player.signedIn && !collection ? playlistCache.get(uri) : undefined;
		loaded = known;
		shown = 30;
		error = "";
		if (!player.signedIn) return;
		let active = true;
		if (collection) {
			void likedSongs.refresh().catch((e) => { if (active) error = errorText(e); });
			return () => { active = false; };
		}
		playlistTracks(uri).then((result) => {
			if (!active) return;
			playlistCache.set(uri, result);
			loaded = result;
		}).catch((e) => {
			// What was loaded before is still worth showing.
			if (active && !known) error = errorText(e);
		});
		return () => { active = false; };
	});

	function select(index?: number) {
		if (current && (index === undefined || selectedIndex === index)) {
			player.send({ action: "toggle" });
		} else {
			void player.playList(uri, tracks, index, playlist ?? null);
		}
	}
</script>

{#if !player.signedIn}
	<p class="text-muted-foreground">Sign in to Spotify to open this playlist.</p>
{:else if error}
	<p role="alert">{error}</p>
	<Button variant="secondary" class="mt-4 px-4" onclick={() => attempt++}>Retry</Button>
{:else if !playlist}
	<div role="status" aria-label="Loading playlist">
		<div class="flex items-end gap-5">
			<Skeleton class="aspect-square w-1/4 max-w-48 rounded-lg" />
			<div class="flex-1 space-y-3"><Skeleton class="h-10 w-1/2" /><Skeleton class="h-4 w-1/3" /></div>
		</div>
		<div class="mt-10">
			{#each { length: 7 }, i (i)}
				<div class="flex items-center gap-3 p-2">
					<Skeleton class="size-10" />
					<div class="flex-1 space-y-2"><Skeleton class="h-3 w-1/3" /><Skeleton class="h-2.5 w-1/5" /></div>
				</div>
			{/each}
		</div>
	</div>
{:else}
	<div class="@container">
		<header class="relative -mx-6 -mt-6 flex items-end gap-5 overflow-hidden p-6 pt-12">
			{#if playlist.image}
				<img class="absolute inset-0 size-full scale-125 object-cover opacity-45 blur-3xl" src={playlist.image} alt="" />
			{/if}
			<div class="from-background to-background/20 absolute inset-0 bg-gradient-to-t"></div>
			<Artwork src={playlist.image} class="w-1/4 max-w-48 rounded-lg shadow-2xl" />
			<div class="relative min-w-0">
				<p class="text-xs font-medium">Playlist</p>
				<h1 class="my-2 text-2xl font-bold tracking-tight wrap-anywhere @lg:text-4xl @3xl:text-6xl">{playlist.name}</h1>
				{#if playlist.description}<p class="line-clamp-2 text-foreground/75 text-sm">{playlist.description}</p>{/if}
				<p class="mt-2 text-sm font-medium">{tracks.length} {tracks.length === 1 ? "song" : "songs"}</p>
			</div>
		</header>
		{#if tracks.length}
			<button class="bg-primary text-primary-foreground hover:bg-primary-active focus-visible:ring-ring/50 my-5 grid size-13 place-items-center rounded-xl transition duration-200 outline-none hover:scale-105 focus-visible:ring-3 active:scale-95"
				{@attach prepareTrack(current ? undefined : tracks[0])}
				aria-label={playing ? "Pause playlist" : "Play playlist"} onclick={() => select()}>
				{#if playing}<Pause fill="currentColor" />{:else}<Play fill="currentColor" />{/if}
			</button>
			<div class="text-muted-foreground mb-2 flex items-center gap-3 border-b px-2 pb-2 text-sm">
				<span class="w-6 text-center">#</span><span class="flex-1">Title</span>
				<span class="hidden w-1/3 @xl:block">Album</span><Clock3 class="mr-18 ml-5 size-4" aria-label="Duration" />
			</div>
			<ol>
				{#each tracks.slice(0, shown) as track, i}
					<li class="hover:bg-accent flex items-center rounded-lg pr-1">
						<div class="group relative flex min-w-0 flex-1 items-center gap-3 rounded-lg p-2 text-left text-sm">
							<button class="focus-visible:ring-ring/50 absolute inset-0 rounded-lg outline-none focus-visible:ring-3"
								aria-current={selectedIndex === i ? "true" : undefined}
								aria-label={`${selectedIndex === i && playing ? "Pause" : "Play"} ${track.title} by ${track.artist}${track.explicit ? ", explicit" : ""}`}
								{@attach prepareTrack(selectedIndex === i ? undefined : track)}
								onclick={() => select(i)}></button>
							<span class="text-muted-foreground pointer-events-none relative grid w-6 place-items-center tabular-nums group-hover:hidden">
								{#if selectedIndex === i && playing}<Volume2 class="text-primary size-4" />{:else}{i + 1}{/if}
							</span>
							<span class="pointer-events-none relative hidden w-6 place-items-center group-hover:grid">
								{#if selectedIndex === i && playing}<Pause class="size-4" />{:else}<Play class="size-4" />{/if}
							</span>
							<Artwork src={track.artwork} class="pointer-events-none size-10" />
							<span class="pointer-events-none relative min-w-0 flex-1">
								<span class="block truncate font-medium {selectedIndex === i ? 'text-primary' : ''}">{track.title}</span>
								<span class="text-muted-foreground block truncate">{#if track.explicit}<ExplicitBadge />{/if}<ArtistLinks {track} /></span>
							</span>
							<span class="text-muted-foreground pointer-events-none relative hidden w-1/3 truncate @xl:block"><AlbumLink {track} text={track.album} /></span>
							<span class="text-muted-foreground pointer-events-none relative w-10 text-right tabular-nums">{formatTime(track.durationMs)}</span>
						</div>
						<LikeButton {track} />
						<QueueActions {track} />
					</li>
				{/each}
				<MoreRows rows={tracks.length - shown} height={56} more={() => (shown += 40)} />
			</ol>
		{:else}
			<p class="text-muted-foreground mt-6">{collection ? "No playable likes yet. Save a song to see it here." : "No playable songs in this playlist."}</p>
		{/if}
	</div>
{/if}
