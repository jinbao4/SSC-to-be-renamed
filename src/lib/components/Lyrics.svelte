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
	import { activeLine, parseLrc, singingPace, sungWords } from "$lib/lrc";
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
	const pace = $derived(lines[active] ? singingPace(lines[active], lines[active + 1]?.timeMs ?? Infinity) : 0);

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
		return `opacity:${Math.max(0.22, 0.6 - away * 0.1)};filter:blur(${Math.min((away - 1) * 0.7, 2.5)}px)`;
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
			// The side padding gives the glow room, so it isn't cut off at the edge.
			"relative -mx-4 flex flex-col items-start gap-[0.7em] overflow-x-hidden overflow-y-auto px-4 text-2xl leading-tight font-extrabold tracking-tight [mask-image:linear-gradient(transparent,#000_var(--fade),#000_60%,#0008_80%,transparent)]",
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
				class="focus-visible:ring-ring/50 shrink-0 origin-left scale-90 rounded-md text-left transition-[opacity,filter,scale] duration-600 ease-[cubic-bezier(0.2,0.9,0.3,1)] outline-none last:mb-[60%] hover:opacity-100! hover:blur-none! focus-visible:ring-3 aria-[current=true]:scale-100"
			>
				{#if line.text}
					{#each line.text.split(/\s+/) as word, w (w)}
						<span
							class={["lyric-word", { sung: i < active || (i === active && w < sung), now: i === active && w === sung - 1 }]}
							style:--sweep={i === active ? `${Math.round((word.length + 1) * pace)}ms` : undefined}>{word}</span
						>{" "}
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
	/* The colour sweeps across each word as it's sung. */
	.lyric-word {
		--dim: color-mix(in oklab, var(--foreground) 45%, transparent);
		display: inline-block;
		margin-block: -0.15em;
		padding-block: 0.15em;
		color: transparent;
		background: linear-gradient(90deg, var(--foreground) 40%, var(--dim) 60%) 100% 0 / 250% 100% no-repeat;
		background-clip: text;
		transition:
			background-position var(--sweep, 300ms) linear,
			translate 500ms ease-out,
			scale 500ms ease-out,
			filter 900ms ease-out;
	}
	.lyric-word.sung {
		background-position: 0 0;
	}
	[aria-current="true"] .lyric-word.sung {
		filter: drop-shadow(0 0 0.35em color-mix(in oklab, var(--foreground) 35%, transparent));
	}
	[aria-current="true"] .lyric-word.now {
		translate: 0 -0.06em;
		scale: 1.04;
		filter: drop-shadow(0 0 0.45em color-mix(in oklab, var(--foreground) 70%, transparent));
		transition-duration: var(--sweep, 300ms), 250ms, 250ms, 250ms;
	}
</style>
