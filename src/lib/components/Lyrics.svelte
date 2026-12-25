<script module lang="ts">
	import { getLyrics } from "$lib/api";
	import type { Lyrics, Track } from "$lib/types";

	// The panel and the lyrics page can both be open, so they share one request.
	let last: { uri: string; found: Promise<Lyrics | null> } | undefined;

	function load(track: Track) {
		if (last?.uri !== track.uri) {
			const request = { uri: track.uri, found: getLyrics(track) };
			last = request;
			request.found.catch(() => {
				if (last === request) last = undefined;
			});
		}
		return last!.found;
	}
</script>

<script lang="ts">
	import { onDestroy, untrack } from "svelte";
	import { prefersReducedMotion } from "svelte/motion";
	import { errorText } from "$lib/api";
	import { activeLine, parseLrc, sungWords } from "$lib/lrc";
	import { player } from "$lib/player.svelte";
	import { cn } from "$lib/utils";

	let { class: className }: { class?: string } = $props();

	let lyrics = $state<Lyrics | null>(null);
	let error = $state<string | null>(null);
	let loading = $state(false);
	let list = $state<HTMLElement>();
	let active = $state(-1);
	let sung = $state(0);
	// Scrolling by hand shows every line clearly and holds off the automatic scrolling.
	let browsing = $state(false);
	let atTop = $state(true);
	let timer: ReturnType<typeof setTimeout>;

	const uri = $derived(player.now?.track.uri);
	const lines = $derived(lyrics?.synced ? parseLrc(lyrics.synced) : []);

	$effect(() => {
		const track = uri ? untrack(() => player.now?.track) : undefined;
		lyrics = null;
		error = null;
		loading = !!track;
		if (!track) return;
		let current = true;
		load(track)
			.then((found) => current && (lyrics = found))
			.catch((e) => current && (error = errorText(e)))
			.finally(() => current && (loading = false));
		return () => (current = false);
	});

	// The player reports its position a few times a second; count on from there in between.
	$effect(() => {
		const position = player.positionMs;
		const playing = player.now?.playing && !player.buffering;
		const since = performance.now();
		let frame = 0;
		function tick() {
			const now = position + (playing ? performance.now() - since : 0);
			const index = activeLine(lines, now);
			active = index;
			sung = index < 0 ? 0 : sungWords(lines[index], lines[index + 1]?.timeMs ?? Infinity, now);
			if (playing) frame = requestAnimationFrame(tick);
		}
		if (lines.length) tick();
		return () => cancelAnimationFrame(frame);
	});

	$effect(() => {
		const line = list?.children[Math.max(0, active)];
		if (!list || !(line instanceof HTMLElement) || browsing) return;
		list.scrollTo({
			top: line.offsetTop + line.offsetHeight / 2 - list.clientHeight * 0.4,
			behavior: prefersReducedMotion.current ? "auto" : "smooth",
		});
	});

	function browse() {
		browsing = true;
		clearTimeout(timer);
		timer = setTimeout(() => (browsing = false), 3000);
	}
	onDestroy(() => clearTimeout(timer));

	function look(index: number) {
		if (index === active) return "";
		if (browsing) return "opacity:.7";
		// Nothing is sung yet, so keep the opening lines easy to read.
		if (active < 0) return `opacity:${Math.max(0.5, 1 - index * 0.12)}`;
		const away = Math.abs(index - active);
		return `opacity:${Math.max(0.3, 0.7 - away * 0.08)};filter:blur(${Math.min((away - 1) * 0.5, 2)}px)`;
	}
</script>

{#if lines.length}
	<div
		bind:this={list}
		onscroll={() => (atTop = (list?.scrollTop ?? 0) < 4)}
		onwheel={browse}
		ontouchmove={browse}
		onfocusin={browse}
		role="group"
		aria-label="Lyrics"
		class={cn(
			"relative flex flex-col items-start gap-[0.6em] overflow-y-auto text-2xl leading-tight font-bold tracking-tight [mask-image:linear-gradient(transparent,#000_var(--fade),#000_65%,transparent)]",
			atTop ? "[--fade:0%]" : "[--fade:15%]",
			className,
		)}
	>
		{#each lines as line, i (i)}
			<button
				style={look(i)}
				aria-current={i === active ? "true" : undefined}
				onclick={() => {
					browsing = false;
					player.send({ action: "seek", value: line.timeMs });
				}}
				class="focus-visible:ring-ring/50 shrink-0 origin-left scale-95 rounded-md text-left transition-[opacity,filter,scale] duration-500 ease-out outline-none last:mb-[60%] hover:opacity-100! hover:blur-none! focus-visible:ring-3 aria-[current=true]:scale-100"
			>
				{#if line.text}
					{#each line.text.split(/\s+/) as word, w (w)}
						<span class={["lyric-word", { sung: i < active || (i === active && w < sung) }]}>{word}{" "}</span>
					{/each}
				{:else}
					<span class="sr-only">Instrumental</span>
					<span aria-hidden="true" class="flex h-[1em] items-center gap-[0.25em]">
						{#each { length: 3 }, d (d)}
							<span
								class="size-[0.35em] rounded-full bg-current {i === active ? 'motion-safe:animate-pulse' : ''}"
								style:animation-delay="{d * 250}ms"
							></span>
						{/each}
					</span>
				{/if}
			</button>
		{/each}
	</div>
{:else if lyrics?.plain}
	<p class={cn("text-foreground/80 overflow-y-auto text-base leading-relaxed whitespace-pre-line", className)}>{lyrics.plain}</p>
{:else}
	<p class="text-muted-foreground text-sm" role="status">
		{#if !uri}Play a song to see its lyrics.
		{:else if loading}Loading lyrics…
		{:else if error}{error}
		{:else}No lyrics for this song.{/if}
	</p>
{/if}

<style>
	.lyric-word {
		color: color-mix(in oklab, var(--foreground) 55%, transparent);
		transition:
			color 350ms ease-out,
			text-shadow 600ms ease-out;
	}
	.lyric-word.sung {
		color: var(--foreground);
	}
	[aria-current="true"] .lyric-word.sung {
		text-shadow: 0 0 0.7em color-mix(in oklab, var(--foreground) 40%, transparent);
	}
</style>
