<script lang="ts">
	import { page } from "$app/state";
	import ArrowUpRight from "@lucide/svelte/icons/arrow-up-right";
	import Minus from "@lucide/svelte/icons/minus";
	import Plus from "@lucide/svelte/icons/plus";
	import RefreshCw from "@lucide/svelte/icons/refresh-cw";
	import Settings2 from "@lucide/svelte/icons/settings-2";
	import { openSpotifyAccount, signIn, errorText, unlockUsage, type UnlockUsage } from "$lib/api";
	import ProfileAvatar from "$lib/components/ProfileAvatar.svelte";
	import SettingRow from "$lib/components/SettingRow.svelte";
	import SpotifyIcon from "$lib/components/SpotifyIcon.svelte";
	import ThemeMenu from "$lib/components/ThemeMenu.svelte";
	import { Button } from "$lib/components/ui/button";
	import { player } from "$lib/player.svelte";
	import { preferences, zoom } from "$lib/preferences.svelte";
	import { spotifySettings } from "$lib/spotifySettings";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { themes } from "$lib/themes.svelte";

	const local = $derived(page.url.searchParams.get("tab") === "ssc");
	const card = "bg-card divide-border divide-y rounded-xl px-4 @lg:px-5";
	const hint = "text-muted-foreground mt-1 text-sm leading-5";
	const tab = "inline-flex items-center justify-center gap-2 rounded-lg px-4 py-2 text-sm font-medium transition-colors hover:bg-accent aria-[current=page]:bg-foreground aria-[current=page]:text-background";

	let usage = $state<UnlockUsage | null>(null);
	let unavailable = $state(false);
	const playing = $derived(player.now?.playing);
	const usageHint = $derived.by(() => {
		if (unavailable) return "Marble couldn’t read the unlock count.";
		if (!usage) return "Checking this Mac…";
		const note = usage.count >= 35
			? "Playback may be limited around 40 unlocks. Spotify hasn’t confirmed that estimate."
			: "Estimated from successful requests by Marble on this Mac.";
		return usage.saved ? note : note + " The count couldn’t be saved.";
	});

	// Refresh on playback changes and age out old entries while Settings is open.
	$effect(() => {
		if (!local) return;
		void playing;
		let active = true;
		const refresh = async () => {
			try {
				const result = await unlockUsage();
				if (active) {
					usage = result;
					unavailable = false;
				}
			} catch {
				if (active) unavailable = true;
			}
		};
		void refresh();
		const timer = window.setInterval(refresh, 15_000);
		return () => {
			active = false;
			window.clearInterval(timer);
		};
	});

	async function account() {
		try {
			if (player.signedIn) await openSpotifyAccount();
			else await signIn();
		} catch (error) {
			player.error = errorText(error);
		}
	}
</script>

<div class="mx-auto max-w-2xl pb-6">
	<h1 class="text-3xl font-bold tracking-tight">Settings</h1>
	<nav aria-label="Settings" class="mt-5 flex gap-1">
		<a class={tab} href="/settings" aria-current={!local ? "page" : undefined}><SpotifyIcon class="size-4" />Spotify</a>
		<a class={tab} href="/settings?tab=ssc" aria-current={local ? "page" : undefined}><Settings2 class="size-4" />Marble</a>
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
				<Button variant="secondary" disabled={player.checkingSession} onclick={account}>
					{#if player.checkingSession}Connecting…{:else if player.signedIn}Manage account <ArrowUpRight />{:else}Sign in to Spotify{/if}
				</Button>
			</div>
			{#if player.signedIn}
				<p class="text-muted-foreground mt-3 text-xs">Manage your plan, privacy and account details in a separate Spotify window.</p>
			{/if}
		</section>
		<p class="text-muted-foreground mt-6 text-sm">Changes save on this device. Open Spotify to manage account-wide settings.</p>
		{#each spotifySettings as section (section.title)}
			<h2 class="mt-7 mb-3 text-lg font-semibold">{section.title}</h2>
			<section class={card} aria-label={section.title}>
				{#each section.settings as setting (setting.label)}<SettingRow {setting} />{/each}
				{#if section.title === "Your Library" && player.signedIn}
					<SettingRow
						setting={{
							label: "Refresh library",
							detail: spotifyData.loading
								? "Refreshing…"
								: `${spotifyData.library.length} playlists · ${spotifyData.dailyMixes.length} Daily Mixes`,
						}}
					>
						<Button variant="secondary" disabled={spotifyData.loading} onclick={() => spotifyData.refresh()}>
							<RefreshCw class={spotifyData.loading ? "animate-spin" : ""} />Refresh
						</Button>
					</SettingRow>
					{#if spotifyData.libraryError || spotifyData.mixesError}
						<p class="text-destructive py-3 text-sm" role="alert">{spotifyData.libraryError || spotifyData.mixesError}</p>
					{/if}
				{/if}
			</section>
		{/each}
	{:else}
		<h2 class="mt-6 mb-3 text-lg font-semibold">Appearance</h2>
		<section class={card}>
			<SettingRow setting={{ label: "Theme", detail: themes.current }}><ThemeMenu /></SettingRow>
			<SettingRow setting={{ label: "Zoom", detail: "Make everything bigger or smaller. ⌘+ and ⌘− work anywhere, and ⌘0 resets it." }}>
				<div class="flex items-center gap-1">
					<Button variant="secondary" size="icon" aria-label="Zoom out" disabled={preferences.values.zoom <= zoom.min} onclick={() => preferences.zoomBy(-1)}><Minus /></Button>
					<button class="hover:bg-accent focus-visible:ring-ring/50 h-8 w-14 rounded-lg text-sm tabular-nums transition-colors duration-200 outline-none focus-visible:ring-3" title="Reset zoom" onclick={() => preferences.resetZoom()}>{preferences.values.zoom}%</button>
					<Button variant="secondary" size="icon" aria-label="Zoom in" disabled={preferences.values.zoom >= zoom.max} onclick={() => preferences.zoomBy(1)}><Plus /></Button>
				</div>
			</SettingRow>
			<SettingRow setting={{ label: "Spicetify themes", detail: "Pick from the community’s colour schemes." }}>
				<Button variant="secondary" href="/themes">Browse</Button>
			</SettingRow>
			<SettingRow setting={{ choice: "effect", label: "Animated effects", detail: "Stars behind the window, or the cover as a spinning record. The Starry Night and Turntable themes turn these on." }} />
			<SettingRow setting={{ preference: "ambience", label: "Colour ambience", detail: "Glow the player and the top of each page with the cover’s colours." }} />
		</section>
		<h2 class="mt-7 mb-3 text-lg font-semibold">Playback</h2>
		<section class={card}>
			<SettingRow setting={{
				label: usage ? `Song unlocks in the last ${usage.hours} hours` : "Recent song unlocks",
				detail: usageHint,
			}}>
				<span class="bg-muted rounded-lg px-3 py-1.5 text-sm font-medium tabular-nums" aria-live="polite">
					{unavailable ? "—" : usage?.count ?? "…"}
				</span>
			</SettingRow>
			<SettingRow setting={{ preference: "autoAdvance", label: "Play next song", detail: "Continue through a playlist when the current song ends." }} />
			<SettingRow setting={{ preference: "preload", label: "Prepare tracks in advance", detail: "Prepare songs when you point at or press them, and the next song in the last five seconds of playback." }} />
			<SettingRow setting={{ preference: "rememberQueue", label: "Remember my queue", detail: "Reopen paused at the last Spotify song and position on this Mac. Private sessions and local files stay out. Turning this off clears the saved queue." }} />
		</section>
		<h2 class="mt-7 mb-3 text-lg font-semibold">History</h2>
		<section class={card}>
			<SettingRow setting={{ preference: "saveRecents", label: "Save recently played songs", detail: "Keep the last 16 songs on this device. Turning this off keeps existing history." }} />
		</section>
	{/if}
</div>
