<script lang="ts">
	import { player } from "$lib/player.svelte";

	const track = $derived(player.now?.track);
</script>

{#if track}
	<div class="flex flex-wrap items-end gap-6">
		{#if track.artwork}
			<img src={track.artwork} alt="" class="size-56 rounded-lg shadow-lg" />
		{/if}
		<div class="min-w-0">
			<h1 class="text-4xl font-semibold">{track.title}</h1>
			<p class="mt-2">{track.artist}</p>
			<p class="text-muted-foreground">{track.album}</p>
		</div>
	</div>
{:else}
	<h1 class="text-2xl font-semibold">Nothing playing</h1>
	<p class="text-muted-foreground mt-2">Sign in to Spotify, then choose a song from Search.</p>
{/if}
