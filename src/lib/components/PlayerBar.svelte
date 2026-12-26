<script lang="ts">
	import LikeButton from "$lib/components/LikeButton.svelte";
	import ExplicitBadge from "$lib/components/ExplicitBadge.svelte";
	import ArtistLinks from "$lib/components/ArtistLinks.svelte";
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import LoaderCircle from "@lucide/svelte/icons/loader-circle";
	import ListMusic from "@lucide/svelte/icons/list-music";
	import MicVocal from "@lucide/svelte/icons/mic-vocal";
	import PanelRight from "@lucide/svelte/icons/panel-right";
	import Pause from "@lucide/svelte/icons/pause";
	import Play from "@lucide/svelte/icons/play";
	import Repeat from "@lucide/svelte/icons/repeat";
	import Shuffle from "@lucide/svelte/icons/shuffle";
	import SkipBack from "@lucide/svelte/icons/skip-back";
	import SkipForward from "@lucide/svelte/icons/skip-forward";
	import Volume2 from "@lucide/svelte/icons/volume-2";
	import VolumeX from "@lucide/svelte/icons/volume-x";
	import { prepareTrack } from "$lib/actions";
	import Ambience from "$lib/components/Ambience.svelte";
	import Artwork from "$lib/components/Artwork.svelte";
	import IconButton from "$lib/components/IconButton.svelte";
	import { Slider } from "$lib/components/ui/slider";
	import { formatTime } from "$lib/lrc";
	import { player } from "$lib/player.svelte";
	import { ui } from "$lib/ui.svelte";

	const now = $derived(player.now);
	const off = $derived(!now);
	const retry = $derived(player.retrySeconds ? formatTime(player.retrySeconds * 1000) : "");
	const playLabel = $derived(
		player.autoResume ? `Cancel automatic resume in ${retry}`
			: retry ? `Resume automatically in ${retry}`
			: player.readyToTry ? "Ready to play. Spotify may still be limiting playback."
			: player.buffering ? "Pause while buffering" : now?.playing ? "Pause" : "Play",
	);

	// The slider builds one entry per step, so it works in whole seconds.
	// While dragging it follows the pointer, and seeks on release.
	let dragging = $state<number | null>(null);
	const length = $derived(Math.max(1, Math.floor((now?.track.durationMs ?? 0) / 1000)));
	const seconds = $derived(dragging ?? Math.min(length, Math.floor(player.positionMs / 1000)));

	function seek(value: number) {
		dragging = null;
		player.positionMs = value * 1000;
		player.send({ action: "seek", value: value * 1000 });
	}

	const volume = $derived(Math.round(now?.volume ?? player.volume));
	let unmuted = 50;

	function toggleMute() {
		if (volume) unmuted = volume;
		player.send({ action: "volume", value: volume ? 0 : unmuted });
	}

	const onLyrics = $derived(page.url.pathname === "/lyrics");
</script>

<footer class="bg-player relative isolate grid grid-cols-[minmax(0,1fr)_minmax(0,1.6fr)_minmax(0,1fr)] items-center gap-4 px-4 py-3">
	<Ambience shape="bar" />
	<div class="flex min-w-0 items-center gap-3">
		{#if now}
			<Artwork src={now.track.artwork} class="size-14" />
			<div class="min-w-0">
				<p class="truncate text-sm font-medium">{now.track.title}</p>
				<p class="text-muted-foreground truncate text-xs">{#if now.track.explicit}<ExplicitBadge />{/if}<ArtistLinks track={now.track} /></p>
			</div>
			<LikeButton track={now.track} />
		{/if}
	</div>

	<div class="mx-auto flex w-full max-w-xl flex-col items-center gap-1">
		<div class="flex items-center gap-2">
			<IconButton
				label="Shuffle"
				disabled={player.queue.items.length < 2}
				aria-pressed={player.shuffle}
				onclick={() => player.toggleShuffle()}><Shuffle /></IconButton
			>
			<IconButton
				label="Previous"
				{@attach prepareTrack(player.adjacent(-1))}
				disabled={!player.canGoBack}
				onclick={() => player.step(-1)}><SkipBack class="size-5 fill-current" /></IconButton
			>
			<IconButton
				label={playLabel}
				variant="default"
				disabled={off}
				class="bg-foreground text-background hover:bg-foreground mx-1 h-9 hover:scale-105 {retry || player.readyToTry ? 'w-auto min-w-14 gap-1.5 px-2.5 text-xs tabular-nums' : 'w-9'}"
				onclick={() => player.send({ action: "toggle" })}
			>
				{#if retry}
					{#if player.autoResume}<Pause class="size-4 fill-current" />
					{:else}<Play class="size-4 fill-current" />{/if}
					{retry}
				{:else if player.readyToTry}<Play class="size-4 fill-current" />Ready
				{:else if player.buffering}<LoaderCircle class="size-5 animate-spin" />
				{:else if now?.playing}<Pause class="size-5 fill-current" />
				{:else}<Play class="size-5 translate-x-px fill-current" />{/if}
			</IconButton>
			<IconButton
				label="Next"
				{@attach prepareTrack(player.adjacent(1))}
				disabled={!player.canSkip}
				onclick={() => player.skip()}><SkipForward class="size-5 fill-current" /></IconButton
			>
			<IconButton
				label="Repeat"
				disabled={!player.queue.current}
				aria-pressed={player.repeat}
				onclick={() => player.toggleRepeat()}><Repeat /></IconButton
			>
		</div>
		<div class="text-muted-foreground flex w-full items-center gap-2 text-xs tabular-nums">
			<span class="w-10 text-right">{formatTime(seconds * 1000)}</span>
			<Slider
				type="single"
				aria-label="Seek"
				aria-valuetext={formatTime(seconds * 1000)}
				class="py-1.5"
				disabled={off}
				max={length}
				value={seconds}
				onValueChange={(value: number) => (dragging = value)}
				onValueCommit={seek}
			/>
			<span class="w-10">{formatTime(now?.track.durationMs ?? 0)}</span>
		</div>
	</div>

	<div class="flex items-center justify-end gap-1">
		<IconButton
			label="Lyrics"
			disabled={!onLyrics && now?.track.uri.startsWith("spotify:episode:")}
			aria-pressed={onLyrics}
			onclick={() => (onLyrics ? history.back() : goto("/lyrics"))}><MicVocal /></IconButton
		>
		<IconButton label="Queue" aria-pressed={ui.panel === "queue"} onclick={() => ui.queueOpen = ui.panel !== "queue"}>
			<ListMusic />
		</IconButton>
		<IconButton
			label="Now playing view"
			aria-pressed={ui.panel === "playing"}
			onclick={() => ui.toggleNowPlaying()}><PanelRight /></IconButton
		>
		<IconButton label={volume ? "Mute" : "Unmute"} disabled={off} onclick={toggleMute}>
			{#if volume}<Volume2 />{:else}<VolumeX />{/if}
		</IconButton>
		<Slider
			type="single"
			aria-label="Volume"
			class="w-24 py-1.5 max-[950px]:w-16 max-[830px]:hidden"
			disabled={off}
			max={100}
			value={volume}
			onValueChange={(value: number) => player.send({ action: "volume", value })}
		/>
	</div>
</footer>
