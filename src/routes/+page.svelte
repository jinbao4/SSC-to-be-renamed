<script lang="ts">
	import { player } from "$lib/player.svelte";

	const track = $derived(player.now?.track);
	const greeting = (() => {
		const h = new Date().getHours();
		if (h < 12) return "Good morning";
		if (h < 18) return "Good afternoon";
		return "Good evening";
	})();
</script>

<h1 class="text-3xl font-bold tracking-tight">{greeting}</h1>

{#if track}
	<div class="mt-8 flex flex-wrap items-end gap-6">
		{#if track.artwork}
			<img src={track.artwork} alt="" class="size-56 rounded-lg shadow-2xl" />
		{/if}
		<div class="min-w-0">
			<p class="text-muted-foreground text-xs font-semibold uppercase tracking-widest">Now playing</p>
			<h2 class="mt-2 text-4xl font-bold">{track.title}</h2>
			<p class="mt-2 text-lg">{track.artist}</p>
			<p class="text-muted-foreground">{track.album}</p>
		</div>
	</div>
{:else}
	<div class="mt-8 rounded-lg bg-white/[0.03] p-8">
		<h2 class="text-xl font-semibold">Nothing playing</h2>
		<p class="text-muted-foreground mt-2">
			{#if player.signedIn}
				Choose a song from Search, or press play in the Spotify window.
			{:else}
				Sign in to Spotify from the sidebar to get started.
			{/if}
		</p>
	</div>
{/if}
