<script lang="ts">
	import Music from "@lucide/svelte/icons/music";
	import { cn } from "$lib/utils";

	let { src, alt = "", class: className }: { src?: string | null; alt?: string; class?: string } = $props();
</script>

<span
	class={cn(
		"bg-muted text-muted-foreground relative grid aspect-square shrink-0 place-items-center overflow-hidden rounded-md",
		className,
	)}
>
	<Music class="size-1/3 opacity-50" aria-hidden="true" />
	{#key src}
		{#if src}
			<img
				{src}
				{alt}
				loading="lazy"
				class="absolute inset-0 size-full object-cover opacity-0 transition-opacity duration-300 data-loaded:opacity-100"
				onload={(e) => e.currentTarget.setAttribute("data-loaded", "")}
			/>
		{/if}
	{/key}
</span>
