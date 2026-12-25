<script lang="ts">
	import Ambience from "$lib/components/Ambience.svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import Lyrics from "$lib/components/Lyrics.svelte";
	import { player } from "$lib/player.svelte";

	const track = $derived(player.now?.track);
</script>

<!-- Fills the page area edge to edge, over its padding. -->
<div
	class="bg-background relative isolate -m-6 flex h-[calc(100%+3rem)] items-center justify-center gap-[6%] overflow-hidden px-[6%] [--muted-foreground:color-mix(in_oklab,var(--foreground)_80%,transparent)]"
>
	<Ambience />
	<h1 class="sr-only">Lyrics</h1>
	{#if track}
		<div class="hidden w-2/5 max-w-sm shrink-0 text-center @2xl:block">
			<Artwork src={track.artwork} class="w-full rounded-xl shadow-2xl" />
			<p class="mt-5 truncate text-2xl font-bold tracking-tight">{track.title}</p>
			<p class="text-muted-foreground mt-1 truncate">{track.artist}</p>
		</div>
		<div class="flex h-full min-w-0 flex-1 flex-col justify-center">
			<Lyrics class="h-full pt-[20vh] text-3xl @4xl:text-4xl" />
		</div>
	{:else}
		<Lyrics />
	{/if}
</div>
