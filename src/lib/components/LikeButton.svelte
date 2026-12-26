<script lang="ts">
	import Heart from "@lucide/svelte/icons/heart";
	import CirclePlus from "@lucide/svelte/icons/circle-plus";
	import LoaderCircle from "@lucide/svelte/icons/loader-circle";
	import { toast } from "svelte-sonner";
	import { errorText } from "$lib/api";
	import { likedSongs } from "$lib/likedSongs.svelte";
	import { player } from "$lib/player.svelte";
	import type { Track } from "$lib/types";

	let { track }: { track: Track } = $props();
	const liked = $derived(likedSongs.has(track.uri));
	const pending = $derived(likedSongs.pending(track.uri));
	const label = $derived(liked ? "Remove from Liked Songs" : "Save to Liked Songs");

	async function change(song: Track, save: boolean) {
		try {
			if (await likedSongs.change(song, save)) {
				toast.success(save ? "Saved to Liked Songs" : "Removed from Liked Songs", { description: song.title });
			}
		} catch (e) {
			toast.error(errorText(e));
		}
	}
</script>

{#if player.signedIn && track.uri.startsWith("spotify:track:")}
	<button
		type="button"
		class="text-muted-foreground hover:bg-foreground/10 hover:text-foreground focus-visible:ring-ring/50 relative grid size-8 shrink-0 place-items-center rounded-full outline-none focus-visible:ring-3 disabled:opacity-60"
		title={label}
		aria-label={`${label} — ${track.title}`}
		disabled={pending}
		onclick={() => change(track, !liked)}
	>
		{#if pending}<LoaderCircle class="size-4 animate-spin" />
		{:else if liked}<Heart class="text-primary size-4 fill-current" />
		{:else if likedSongs.detail}<Heart class="size-4" />
		{:else}<CirclePlus class="size-4" />{/if}
	</button>
{/if}
