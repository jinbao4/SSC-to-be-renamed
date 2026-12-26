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
	import { activeLine, parseLrc, singingPace, timeWords, type LyricWord } from "$lib/lrc";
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
	const pace = $derived(singingPace(lines));
	const words = $derived(lines.map((line, i) => timeWords(line, lines[i + 1]?.timeMs ?? Infinity, pace)));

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

	// Derived, so other changes to the player don't restart the count below.
	const playing = $derived(!!player.now?.playing && !player.buffering);

	// Follow the audio itself. Without it, count on from the last position the player gave.
	$effect(() => {
		const position = player.positionMs;
		const since = performance.now();
		let next: ReturnType<typeof setTimeout>;
		let frame = 0;
		function tick() {
			const now = player.playheadMs() ?? position + (playing ? performance.now() - since : 0);
			const index = activeLine(lines, now);
			active = index;
			sung = index < 0 ? 0 : words[index].filter((word) => word.startMs <= now).length;
			if (!playing) return;
			// Sleep until the next word or line. The audio is asked again each time, so it stays in step.
			// Waiting for a frame as well means nothing runs while the window is hidden.
			const due = Math.min(words[index]?.[sung]?.startMs ?? Infinity, lines[index + 1]?.timeMs ?? Infinity);
			if (due !== Infinity) next = setTimeout(() => (frame = requestAnimationFrame(tick)), Math.max(0, due - now));
		}
		if (lines.length) tick();
		return () => {
			clearTimeout(next);
			cancelAnimationFrame(frame);
		};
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
	// Only a mouse that really moves lights up a line. Lines also pass under a resting one as they scroll.
	let pointing = $state(false);
	let rest: ReturnType<typeof setTimeout>;
	let lastX = NaN;
	let lastY = NaN;
	function point(event: PointerEvent) {
		const moved = event.screenX !== lastX || event.screenY !== lastY;
		const first = Number.isNaN(lastX);
		lastX = event.screenX;
		lastY = event.screenY;
		if (!moved || first) return;
		pointing = true;
		clearTimeout(rest);
		rest = setTimeout(() => (pointing = false), 1500);
	}
	onDestroy(() => {
		clearTimeout(timer);
		clearTimeout(rest);
	});

	const grow = "block scale-90 transition-[scale] duration-600 ease-[cubic-bezier(0.2,0.9,0.3,1)] group-aria-[current=true]:scale-100";

	function look(index: number) {
		// Always keep a blur, even of nothing. Adding or removing the filter redraws the line, which flashes.
		if (index === active) return "opacity:1;filter:blur(0px)";
		if (browsing) return "opacity:.7;filter:blur(0px)";
		// Nothing is sung yet, so keep the opening lines easy to read.
		if (active < 0) return `opacity:${Math.max(0.5, 1 - index * 0.12)};filter:blur(0px)`;
		const away = Math.abs(index - active);
		return `opacity:${Math.max(0.22, 0.6 - away * 0.1)};filter:blur(${Math.min(away * 0.5, 2.5)}px)`;
	}
</script>

{#snippet word(i: number, w: number, { text, ms }: LyricWord)}
	<span
		class={["lyric-word", { sung: i < active || (i === active && w < sung), now: i === active && w === sung - 1, held: ms > 750 }]}
		style:--sweep={i === active ? `${Math.round(ms)}ms` : undefined}>{text}</span
	>{" "}
{/snippet}

{#snippet voice(i: number, backing: boolean)}
	{#each words[i] as item, w (w)}
		{#if item.backing === backing}{@render word(i, w, item)}{/if}
	{/each}
{/snippet}

{#if lines.length}
	<div
		bind:this={list}
		onscroll={() => (atTop = (list?.scrollTop ?? 0) < 4)}
		onwheel={browse}
		onpointermove={point}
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
				class={[
					"group focus-visible:ring-ring/50 w-full shrink-0 rounded-md text-left transition-[opacity,filter] duration-600 outline-none last:mb-[60%] focus-visible:ring-3",
					pointing && "hover:opacity-100! hover:[filter:blur(0px)]!",
					// Lines get ready while they're still faint, so nothing is redrawn as they light up.
					{ near: i >= active - 3 && i <= active + 5, ready: i >= active - 1 && i <= active + 3 },
				]}
			>
				{#if words[i].length}
					{#if words[i].some((word) => !word.backing)}
						<span class="{grow} origin-left">{@render voice(i, false)}</span>
					{/if}
					{#if words[i].some((word) => word.backing)}
						<!-- Voices behind the singer go smaller, on the other side. -->
						<span class="{grow} mt-[0.2em] origin-right pl-[20%] text-right text-[0.68em] font-bold opacity-80">
							<span class="sr-only">Background: </span>{@render voice(i, true)}
						</span>
					{/if}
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
	.near {
		will-change: opacity, filter;
	}
	.near > span {
		will-change: scale;
	}
	.ready .lyric-word {
		will-change: translate, scale, filter;
	}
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
	/* A long word keeps swelling for as long as it's sung. */
	[aria-current="true"] .lyric-word.now.held {
		scale: 1.09;
		filter: drop-shadow(0 0 0.6em color-mix(in oklab, var(--foreground) 85%, transparent));
		transition-duration: var(--sweep), 400ms, var(--sweep), var(--sweep);
	}
</style>
