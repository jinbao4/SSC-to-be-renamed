<script lang="ts">
	import ExplicitBadge from "$lib/components/ExplicitBadge.svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { X } from "@lucide/svelte";
	import Ambience from "$lib/components/Ambience.svelte";
	import Artwork from "$lib/components/Artwork.svelte";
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

<aside class="bg-background [--muted-foreground:color-mix(in_oklab,var(--foreground)_80%,transparent)] relative isolate flex w-80 shrink-0 flex-col overflow-hidden rounded-xl">
	<Ambience />
	<div class="flex h-14 shrink-0 items-center justify-between pr-2 pl-4">
		<p class="truncate text-sm font-semibold">{playlist?.name ?? "Now playing"}</p>
		<IconButton label="Close" onclick={() => (ui.nowPlayingOpen = false)}><X /></IconButton>
	</div>

	<div class="flex min-h-0 flex-1 flex-col overflow-y-auto px-4 pb-4 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
		{#if track}
			<Artwork src={track.artwork} class="w-full rounded-lg" />

			<div class="mt-4">
				<p class="text-xl font-semibold tracking-tight">{track.title}</p>
				<p class="text-muted-foreground">{#if track.explicit}<ExplicitBadge />{/if}{track.artist}</p>
			</div>

			{#if page.url.pathname !== "/lyrics"}
				<div class="bg-foreground/5 mt-5 rounded-lg p-4">
					<p class="mb-3 text-sm font-semibold">Lyrics</p>
					<Lyrics class="max-h-72" />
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
