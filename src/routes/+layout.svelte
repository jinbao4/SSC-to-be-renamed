<script lang="ts">
	import "../app.css";
	import { onMount } from "svelte";
	import PlayerBar from "$lib/components/PlayerBar.svelte";
	import Sidebar from "$lib/components/Sidebar.svelte";
	import { player } from "$lib/player.svelte";

	let { children } = $props();

	onMount(() => player.start());
</script>

<div class="flex h-screen flex-col bg-black">
	<div class="flex min-h-0 flex-1 gap-2 p-2 pb-0">
		<Sidebar />
		<main class="min-w-0 flex-1 overflow-y-auto rounded-lg bg-gradient-to-b from-white/[0.06] to-background p-8">
			{#if player.error}
				<p role="status" class="bg-muted mb-6 rounded-md px-4 py-2 text-sm">{player.error}</p>
			{/if}
			{@render children()}
		</main>
	</div>
	<PlayerBar />
</div>
