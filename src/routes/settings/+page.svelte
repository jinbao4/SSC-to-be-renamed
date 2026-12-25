<script lang="ts">
	import { page } from "$app/state";
	import { ArrowUpRight, RefreshCw, Music2, Settings2 } from "@lucide/svelte";
	import { openSpotifyAccount, signIn, errorText } from "$lib/api";
	import ProfileAvatar from "$lib/components/ProfileAvatar.svelte";
	import ThemeMenu from "$lib/components/ThemeMenu.svelte";
	import { Button } from "$lib/components/ui/button";
	import { player } from "$lib/player.svelte";
	import { preferences, type Preference } from "$lib/preferences.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { themes } from "$lib/themes.svelte";

	const local = $derived(page.url.searchParams.get("tab") === "ssc");
	const card = "bg-card divide-border divide-y rounded-xl px-4 @lg:px-5";
	const row = "flex items-center justify-between gap-4 py-4";
	const hint = "text-muted-foreground mt-1 text-sm leading-5";
	const tab = "inline-flex items-center justify-center gap-2 rounded-full px-4 py-2 text-sm font-medium transition-colors hover:bg-accent aria-[current=page]:bg-foreground aria-[current=page]:text-background";

	async function account() {
		try {
			if (player.signedIn) await openSpotifyAccount();
			else await signIn();
		} catch (error) {
			player.error = errorText(error);
		}
	}
</script>

{#snippet toggle(name: Preference, label: string, detail: string)}
	<div class={row}>
		<div>
			<p class="text-sm font-medium">{label}</p>
			<p id={name} class={hint}>{detail}</p>
		</div>
		<button role="switch" aria-checked={preferences.values[name]} aria-label={label} aria-describedby={name}
			class="bg-muted-foreground/50 aria-checked:bg-primary focus-visible:ring-ring group flex h-6 w-11 shrink-0 items-center rounded-full p-1 transition-colors focus-visible:ring-2"
			onclick={() => preferences.toggle(name)}>
			<span class="size-4 rounded-full bg-white shadow transition-transform group-aria-checked:translate-x-5 group-aria-checked:bg-primary-foreground"></span>
		</button>
	</div>
{/snippet}

<div class="mx-auto max-w-2xl pb-6">
	<h1 class="text-3xl font-bold tracking-tight">Settings</h1>
	<nav aria-label="Settings" class="mt-5 flex gap-1">
		<a class={tab} href="/settings" aria-current={!local ? "page" : undefined}><Music2 class="size-4" />Spotify</a>
		<a class={tab} href="/settings?tab=ssc" aria-current={local ? "page" : undefined}><Settings2 class="size-4" />SSC</a>
	</nav>

	{#if preferences.saveFailed}
		<p role="alert" class="text-destructive mt-5 text-sm">Storage is unavailable. Changes will last only for this session.</p>
	{/if}

	{#if !local}
		<section class="mt-6">
			<div class="from-primary/15 to-card flex flex-wrap items-center gap-4 rounded-xl bg-gradient-to-br p-5">
				<ProfileAvatar size="size-14 text-xl" />
				<div class="min-w-0 flex-1">
					<p class="truncate text-xl font-semibold">{spotifyData.profile?.name ?? (player.signedIn ? "Spotify account" : "Guest")}</p>
					<p class={hint}>{player.signedIn ? "Connected to Spotify" : "Signed out"}</p>
				</div>
				<Button variant="secondary" class="rounded-full" onclick={account}>
					{#if player.signedIn}Manage account <ArrowUpRight />{:else}Sign in to Spotify{/if}
				</Button>
			</div>
			{#if player.signedIn}
				<p class="text-muted-foreground mt-3 text-xs">Manage your plan, privacy and account details in a separate Spotify window.</p>
			{/if}
		</section>
		<h2 class="mt-8 mb-3 text-lg font-semibold">Spotify in SSC</h2>
		<section class={card}>
			{@render toggle("hideExplicitSearch", "Hide explicit search results", "Hide tracks marked E in SSC search. Your Spotify account settings stay the same.")}
			{@render toggle("showMixes", "Made for you", "Show your Daily Mixes on Home.")}
			{#if player.signedIn}
				<div class={row}>
					<div>
						<p class="text-sm font-medium">Refresh library</p>
						<p class={hint} aria-live="polite">{spotifyData.loading ? "Refreshing…" : `${spotifyData.library.length} playlists · ${spotifyData.dailyMixes.length} Daily Mixes`}</p>
					</div>
					<Button variant="secondary" size="sm" class="rounded-full" disabled={spotifyData.loading} onclick={() => spotifyData.refresh()}>
						<RefreshCw class={spotifyData.loading ? "animate-spin" : ""} />Refresh
					</Button>
				</div>
				{#if spotifyData.libraryError || spotifyData.mixesError}
					<p class="text-destructive py-3 text-sm" role="alert">{spotifyData.libraryError || spotifyData.mixesError}</p>
				{/if}
			{/if}
		</section>
	{:else}
		<h2 class="mt-6 mb-3 text-lg font-semibold">Appearance</h2>
		<section class={card}>
			<div class={row}>
				<div class="min-w-0">
					<p class="text-sm font-medium">Theme</p>
					<p class="text-muted-foreground mt-1 truncate text-sm">{themes.current}</p>
				</div>
				<ThemeMenu />
			</div>
		</section>
		<h2 class="mt-7 mb-3 text-lg font-semibold">Playback</h2>
		<section class={card}>
			{@render toggle("autoAdvance", "Play next song", "Continue through a playlist when the current song ends.")}
			{@render toggle("preload", "Prepare tracks in advance", "Look up upcoming and hovered tracks to reduce the wait before playback.")}
		</section>
		<h2 class="mt-7 mb-3 text-lg font-semibold">History</h2>
		<section class={card}>
			{@render toggle("saveRecents", "Save recently played songs", "Keep the last 16 songs on this device. Turning this off keeps existing history.")}
		</section>
	{/if}
</div>
