<script lang="ts">
	import { Pause, Play, Repeat, Shuffle, SkipBack, SkipForward, Volume2 } from "@lucide/svelte";
	import { Button } from "$lib/components/ui/button";
	import { formatTime } from "$lib/lrc";
	import { player } from "$lib/player.svelte";

	const now = $derived(player.now);
	const off = $derived(!now);
</script>

<footer class="bg-card grid grid-cols-[1fr_minmax(0,2fr)_1fr] items-center gap-4 border-t px-4 py-3">
	<div class="flex min-w-0 items-center gap-3">
		{#if now?.track.artwork}
			<img src={now.track.artwork} alt="" class="size-12 rounded" />
		{/if}
		<div class="min-w-0 text-sm">
			<p class="truncate font-medium">{now?.track.title ?? "Nothing playing"}</p>
			<p class="text-muted-foreground truncate">{now?.track.artist ?? ""}</p>
		</div>
	</div>

	<div class="flex flex-col items-center gap-1">
		<div class="flex items-center gap-1">
			<Button variant="ghost" size="icon" aria-label="Shuffle" aria-pressed={now?.shuffle ?? false} disabled={off}
				class="aria-pressed:text-foreground text-muted-foreground"
				onclick={() => player.send({ action: "shuffle", value: !now?.shuffle })}><Shuffle /></Button>
			<Button variant="ghost" size="icon" aria-label="Previous" disabled={off}
				onclick={() => player.send({ action: "previous" })}><SkipBack /></Button>
			<Button size="icon" aria-label={now?.playing ? "Pause" : "Play"} disabled={off}
				onclick={() => player.send({ action: "toggle" })}>
				{#if now?.playing}<Pause />{:else}<Play />{/if}
			</Button>
			<Button variant="ghost" size="icon" aria-label="Next" disabled={off}
				onclick={() => player.send({ action: "next" })}><SkipForward /></Button>
			<Button variant="ghost" size="icon" aria-label="Repeat" aria-pressed={now?.repeat ?? false} disabled={off}
				class="aria-pressed:text-foreground text-muted-foreground"
				onclick={() => player.send({ action: "repeat", value: !now?.repeat })}><Repeat /></Button>
		</div>
		<div class="text-muted-foreground flex w-full items-center gap-2 text-xs tabular-nums">
			<span>{formatTime(player.positionMs)}</span>
			<input type="range" aria-label="Position" class="accent-primary min-w-0 flex-1" disabled={off}
				min="0" max={now?.track.durationMs ?? 1} value={player.positionMs}
				onchange={(e) => player.send({ action: "seek", value: e.currentTarget.valueAsNumber })} />
			<span>{formatTime(now?.track.durationMs ?? 0)}</span>
		</div>
	</div>

	<label class="flex items-center justify-end gap-2">
		<Volume2 class="text-muted-foreground size-4" />
		<input type="range" aria-label="Volume" class="accent-primary w-24" disabled={off}
			min="0" max="100" value={now?.volume ?? 0}
			onchange={(e) => player.send({ action: "volume", value: e.currentTarget.valueAsNumber })} />
	</label>
</footer>
