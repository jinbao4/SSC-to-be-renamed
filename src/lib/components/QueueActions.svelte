<script lang="ts">
	import ArrowDown from "@lucide/svelte/icons/arrow-down";
	import ArrowUp from "@lucide/svelte/icons/arrow-up";
	import Ellipsis from "@lucide/svelte/icons/ellipsis";
	import ListEnd from "@lucide/svelte/icons/list-end";
	import ListPlus from "@lucide/svelte/icons/list-plus";
	import ListStart from "@lucide/svelte/icons/list-start";
	import Trash2 from "@lucide/svelte/icons/trash-2";
	import { toast } from "svelte-sonner";
	import * as Menu from "$lib/components/ui/dropdown-menu";
	import { player } from "$lib/player.svelte";
	import type { Track } from "$lib/types";
	import { ui } from "$lib/ui.svelte";

	let { track, at, class: className = "" }: { track: Track; at?: number; class?: string } = $props();

	// A long list has a menu on every row, so each one is only built when it's first opened.
	let used = $state(false);
	let open = $state(false);
	const look = $derived(`text-muted-foreground hover:bg-foreground/10 hover:text-foreground focus-visible:ring-ring/50 data-[state=open]:bg-foreground/10 grid size-8 shrink-0 place-items-center rounded-lg outline-none focus-visible:ring-3 ${className}`);

	function add(next: boolean) {
		player.enqueue(track, next);
		toast.success(next ? "Playing next" : "Added to queue", {
			id: "ssc-enqueued", description: track.title, duration: 2800,
			action: { label: "View queue", onClick: () => { ui.queueOpen = true; } },
		});
	}
</script>

{#if !used}
	<button
		type="button"
		aria-label={`Queue options for ${track.title}`}
		aria-haspopup="menu"
		aria-expanded="false"
		title="Queue options"
		class={look}
		onclick={() => (used = open = true)}
	>
		<Ellipsis class="size-4.5" />
	</button>
{:else}
<Menu.Root bind:open>
	<Menu.Trigger
		aria-label={`Queue options for ${track.title}`}
		title="Queue options"
		class={look}
	>
		<Ellipsis class="size-4.5" />
	</Menu.Trigger>
	<Menu.Content align="end" class="min-w-44">
		{#if at === undefined}
			{#if player.queue.current}
				<Menu.Item onSelect={() => add(true)}><ListStart />Play next</Menu.Item>
			{/if}
			<Menu.Item onSelect={() => add(false)}><ListPlus />Add to queue</Menu.Item>
		{:else}
			<Menu.Item disabled={at <= player.queue.cursor + 1} onSelect={() => player.moveQueued(at!, player.queue.cursor + 1)}><ListStart />Play next</Menu.Item>
			<Menu.Item disabled={at <= player.queue.cursor + 1} onSelect={() => player.moveQueued(at!, at! - 1)}><ArrowUp />Move up</Menu.Item>
			<Menu.Item disabled={at >= player.queue.items.length - 1} onSelect={() => player.moveQueued(at!, at! + 1)}><ArrowDown />Move down</Menu.Item>
			<Menu.Item disabled={at >= player.queue.items.length - 1} onSelect={() => player.moveQueued(at!, player.queue.items.length - 1)}><ListEnd />Move to end</Menu.Item>
			<Menu.Separator />
			<Menu.Item onSelect={() => player.removeQueued(at!)}><Trash2 />Remove from queue</Menu.Item>
		{/if}
	</Menu.Content>
</Menu.Root>
{/if}
