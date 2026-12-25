<script lang="ts" generics="T">
	import type { Snippet } from "svelte";
	import { errorText } from "$lib/api";
	import { Button } from "$lib/components/ui/button";
	import { Skeleton } from "$lib/components/ui/skeleton";
	import { player } from "$lib/player.svelte";

	/** Loads what a page shows, with its sign-in, loading and error states. */
	let { uri, name, load, round = false, children }: {
		uri: string;
		/** What this page is, such as "artist". */
		name: string;
		load: (uri: string) => Promise<T>;
		round?: boolean;
		children: Snippet<[T]>;
	} = $props();

	let data = $state.raw<T | null>(null);
	let error = $state("");
	let attempt = $state(0);

	$effect(() => {
		attempt;
		data = null;
		error = "";
		if (!player.signedIn) return;
		let active = true;
		load(uri).then(
			(result) => { if (active) data = result; },
			(e) => { if (active) error = errorText(e); },
		);
		return () => { active = false; };
	});
</script>

{#if !player.signedIn}
	<p class="text-muted-foreground">Sign in to Spotify to open this {name}.</p>
{:else if error}
	<p role="alert">{error}</p>
	<Button variant="secondary" class="mt-4 px-4" onclick={() => attempt++}>Retry</Button>
{:else if data}
	{@render children(data)}
{:else}
	<div role="status" aria-label="Loading {name}">
		<div class="flex items-end gap-5 pt-6">
			<Skeleton class="aspect-square w-1/4 max-w-48 {round ? 'rounded-full' : 'rounded-lg'}" />
			<div class="flex-1 space-y-3"><Skeleton class="h-10 w-1/2" /><Skeleton class="h-4 w-1/3" /></div>
		</div>
		<div class="mt-10">
			{#each { length: 6 }, i (i)}
				<div class="flex items-center gap-3 p-2">
					<Skeleton class="size-10" />
					<div class="flex-1 space-y-2"><Skeleton class="h-3 w-1/3" /><Skeleton class="h-2.5 w-1/5" /></div>
				</div>
			{/each}
		</div>
	</div>
{/if}
