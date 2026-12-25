<script lang="ts">
	import type { Snippet } from "svelte";
	import Artwork from "$lib/components/Artwork.svelte";

	let { image, kind, title, round = false, children }: {
		image: string | null;
		/** The small label over the title, such as "Album". */
		kind: string;
		title: string;
		round?: boolean;
		children?: Snippet;
	} = $props();
</script>

<header class="relative -mx-6 -mt-6 flex items-end gap-5 overflow-hidden p-6 pt-12">
	{#if image}
		<img class="absolute inset-0 size-full scale-125 object-cover opacity-45 blur-3xl" src={image} alt="" />
	{/if}
	<div class="from-background to-background/20 absolute inset-0 bg-gradient-to-t"></div>
	<Artwork src={image} class="w-1/4 max-w-48 shadow-2xl {round ? 'rounded-full' : 'rounded-lg'}" />
	<div class="relative min-w-0">
		<p class="text-xs font-medium">{kind}</p>
		<h1 class="my-2 text-2xl font-bold tracking-tight wrap-anywhere @lg:text-4xl @3xl:text-6xl">{title}</h1>
		{@render children?.()}
	</div>
</header>
