<script lang="ts">
	import QueueActions from "$lib/components/QueueActions.svelte";
	import ExplicitBadge from "$lib/components/ExplicitBadge.svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { X } from "@lucide/svelte";
	import Ambience from "$lib/components/Ambience.svelte";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import Cover from "$lib/components/Cover.svelte";
	import Lyrics from "$lib/components/Lyrics.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import { player } from "$lib/player.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { ui } from "$lib/ui.svelte";

	const track = $derived(player.now?.track);
	const playlist = $derived(
		[...spotifyData.library, ...spotifyData.dailyMixes].find((p) => p.uri === player.playlistUri),
	);
</script>

<aside data-part="now-playing" class="bg-background [--muted-foreground:color-mix(in_oklab,var(--foreground)_80%,transparent)] relative isolate flex w-80 shrink-0 flex-col overflow-hidden rounded-(--panel-radius)">
	<Ambience />
	<div class="flex h-14 shrink-0 items-center justify-between pr-2 pl-4">
		<p class="truncate text-sm font-semibold">{playlist?.name ?? "Now playing"}</p>
		<IconButton label="Close" onclick={() => (ui.nowPlayingOpen = false)}><X /></IconButton>
	</div>

	<div class="flex min-h-0 flex-1 flex-col overflow-y-auto px-4 pb-4">
		{#if track}
			<Cover src={track.artwork} class="rounded-lg" />

			<div class="mt-4">
				<div class="flex items-center justify-between gap-2">
					<p class="min-w-0 text-xl font-semibold tracking-tight wrap-anywhere">{track.title}</p>
					<QueueActions {track} />
				</div>
				<p class="text-muted-foreground">{#if track.explicit}<ExplicitBadge />{/if}<ArtistLinks {track} /></p>
			</div>

			{#if page.url.pathname !== "/lyrics"}
				<div data-card class="bg-foreground/5 mt-5 rounded-lg p-4">
					<p class="mb-3 text-sm font-semibold">Lyrics</p>
					<Lyrics class="max-h-72 text-xl" />
				</div>
			{/if}
			<!-- Kept quiet on purpose, at the very bottom. -->
			<button
				class="text-foreground/40 hover:text-foreground/80 focus-visible:text-foreground mx-auto mt-auto pt-6 text-[11px] transition-colors duration-200 outline-none focus-visible:underline"
				onclick={() => {
					if (!track) return;
					ui.query = [track.title, track.artist.split(", ")[0]].join(" ").trim();
					void goto("/search");
				}}>Find other versions</button
			>
		{:else}
			<p class="text-muted-foreground mt-10 text-center text-sm">Nothing playing.</p>
		{/if}
	</div>
</aside>
