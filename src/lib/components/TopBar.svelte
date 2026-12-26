<script lang="ts">
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import ChevronLeft from "@lucide/svelte/icons/chevron-left";
	import ChevronRight from "@lucide/svelte/icons/chevron-right";
	import House from "@lucide/svelte/icons/house";
	import LogIn from "@lucide/svelte/icons/log-in";
	import PanelLeft from "@lucide/svelte/icons/panel-left";
	import Search from "@lucide/svelte/icons/search";
	import X from "@lucide/svelte/icons/x";
	import { getCurrentWindow } from "@tauri-apps/api/window";
	import { desktop, errorText, signIn } from "$lib/api";
	import IconButton from "$lib/components/IconButton.svelte";
	import ProfileMenu from "$lib/components/ProfileMenu.svelte";
	import ThemeMenu from "$lib/components/ThemeMenu.svelte";
	import { Button } from "$lib/components/ui/button";
	import { preferences } from "$lib/preferences.svelte";
	import { player } from "$lib/player.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";
	import { ui } from "$lib/ui.svelte";

	let input = $state<HTMLInputElement>();

	// On a Mac, the window's own buttons sit inside this bar, except in full screen.
	const mac = desktop() && navigator.userAgent.includes("Mac");
	let fullscreen = $state(false);
	$effect(() => {
		if (!mac) return;
		const current = getCurrentWindow();
		const check = () => void current.isFullscreen().then((value) => (fullscreen = value), () => {});
		check();
		const stop = current.onResized(check);
		return () => void stop.then((unlisten) => unlisten(), () => {});
	});

	// Results update as you type; the search page reads the same query.
	function openSearch() {
		if (page.url.pathname !== "/search") void goto("/search", { keepFocus: true });
	}

	async function run(action: () => Promise<void>) {
		player.error = null;
		try {
			await action();
		} catch (error) {
			player.error = errorText(error);
		}
	}
</script>

<!-- The window can be dragged by any empty part of the bar. The buttons keep their size when Marble is zoomed. -->
<header
	data-tauri-drag-region="deep"
	style:padding-left={mac && !fullscreen ? `${9200 / preferences.values.zoom}px` : undefined}
	class="grid grid-cols-[minmax(max-content,1fr)_minmax(0,28rem)_minmax(max-content,1fr)] items-center gap-4 px-4 py-2.5 select-none"
>
	<div class="flex items-center gap-1">
		<IconButton
			label={preferences.values.slimLibrary ? "Expand library" : "Shrink library"}
			aria-expanded={!preferences.values.slimLibrary}
			onclick={() => preferences.toggle("slimLibrary")}
		>
			<PanelLeft />
		</IconButton>
		<IconButton label="Back" onclick={() => history.back()}><ChevronLeft class="size-5" /></IconButton>
		<IconButton label="Forward" onclick={() => history.forward()}><ChevronRight class="size-5" /></IconButton>
	</div>

	<div class="flex items-center gap-2">
		<IconButton
			label="Home"
			href="/"
			aria-current={page.url.pathname === "/" ? "page" : undefined}
			class="bg-secondary aria-[current=page]:text-foreground size-11 rounded-xl"
		>
			<House class="size-5" />
		</IconButton>
		<form
			role="search"
			data-tauri-drag-region="false"
			onsubmit={(event) => {
				event.preventDefault();
				openSearch();
			}}
			class="bg-secondary focus-within:ring-ring/60 flex h-11 min-w-0 flex-1 items-center gap-3 rounded-xl pr-1.5 pl-4 ring-2 ring-transparent transition duration-200"
		>
			<Search class="text-muted-foreground size-5 shrink-0" />
			<input
				bind:this={input}
				bind:value={ui.query}
				oninput={openSearch}
				placeholder="What do you want to play?"
				aria-label="Search"
				class="placeholder:text-muted-foreground min-w-0 flex-1 bg-transparent text-sm outline-none"
			/>
			{#if ui.query}
				<IconButton
					label="Clear search"
					onclick={() => {
						ui.query = "";
						input?.focus();
					}}><X /></IconButton
				>
			{/if}
		</form>
	</div>

	<div class="flex items-center justify-end gap-2">
		<ThemeMenu />
		{#if player.checkingSession}
			<span class="text-muted-foreground text-xs" role="status">Connecting…</span>
		{:else if !player.signedIn}
			<Button size="lg" class="hover:bg-primary-active px-4" onclick={() => run(signIn)}>
				<LogIn />{player.sessionInterrupted ? "Sign in again" : "Sign in"}
			</Button>
		{:else if player.sessionInterrupted}
			{#if !spotifyData.profileChecked}
				<span class="text-muted-foreground text-xs" role="status">Checking account…</span>
			{:else if !spotifyData.profile?.account}
				<Button title="Marble couldn’t confirm your account. Your queue is paused." onclick={() => spotifyData.refresh()}>
					Check account again
				</Button>
			{/if}
		{/if}
		<ProfileMenu />
	</div>
</header>
