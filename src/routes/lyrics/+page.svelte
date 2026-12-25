<script lang="ts">
	import Ambience from "$lib/components/Ambience.svelte";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import Cover from "$lib/components/Cover.svelte";
	import Lyrics from "$lib/components/Lyrics.svelte";
	import { player } from "$lib/player.svelte";

	const track = $derived(player.now?.track);
</script>

<!-- Fills the page area edge to edge, over its padding. -->
<div
	class="bg-background relative isolate -m-6 flex h-[calc(100%+3rem)] items-center justify-center gap-[6%] overflow-hidden px-[6%] [--muted-foreground:color-mix(in_oklab,var(--foreground)_80%,transparent)]"
>
	<Ambience />
	<!-- Keeps the words readable over a white cover. -->
	<div class="bg-background/55 absolute inset-0 -z-10"></div>
	<h1 class="sr-only">Lyrics</h1>
	{#if track}
		<div class="hidden w-2/5 max-w-sm shrink-0 text-center @2xl:block">
			<Cover src={track.artwork} class="rounded-xl shadow-2xl" />
			<p class="mt-5 truncate text-2xl font-bold tracking-tight">{track.title}</p>
			<p class="text-muted-foreground mt-1 truncate"><ArtistLinks {track} /></p>
		</div>
		<div class="flex h-full min-w-0 flex-1 flex-col justify-center">
			<Lyrics class="h-full pt-[20vh] text-3xl @4xl:text-4xl" />
		</div>
	{:else}
		<Lyrics />
	{/if}
</div>
