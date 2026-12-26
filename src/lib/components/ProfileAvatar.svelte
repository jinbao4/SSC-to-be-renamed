<script lang="ts">
	import UserRound from "@lucide/svelte/icons/user-round";
	import { spotifyData } from "$lib/spotifyData.svelte";
	let { size = "size-9" }: { size?: string } = $props();
	const profile = $derived(spotifyData.profile);
</script>

<span class="bg-secondary text-foreground relative grid shrink-0 place-items-center overflow-hidden rounded-lg font-semibold {size}">
	{#if profile?.name}
		{Array.from(profile.name)[0]?.toUpperCase()}
	{:else}
		<UserRound class="size-1/2" aria-hidden="true" />
	{/if}
	{#key profile?.image}
		{#if profile?.image}
			<img src={profile.image} alt="" class="absolute inset-0 size-full object-cover" onerror={(event) => event.currentTarget.setAttribute("hidden", "")} />
		{/if}
	{/key}
</span>
