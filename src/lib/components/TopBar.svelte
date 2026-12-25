<script lang="ts">
	import { goto } from "$app/navigation";
	import { page } from "$app/state";
	import { ChevronLeft, ChevronRight, House, LogIn, LogOut, Search, X } from "@lucide/svelte";
	import { errorText, signIn, signOut } from "$lib/api";
	import IconButton from "$lib/components/IconButton.svelte";
	import ThemeMenu from "$lib/components/ThemeMenu.svelte";
	import { Button } from "$lib/components/ui/button";
	import { player } from "$lib/player.svelte";
	import { ui } from "$lib/ui.svelte";

	let input = $state<HTMLInputElement>();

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

<header class="grid grid-cols-[1fr_minmax(0,28rem)_1fr] items-center gap-4 px-4 py-2.5">
	<div class="flex items-center gap-1">
		<span class="text-primary mr-3 text-xl font-bold tracking-tight">SSC</span>
		<IconButton label="Back" onclick={() => history.back()}><ChevronLeft class="size-5" /></IconButton>
		<IconButton label="Forward" onclick={() => history.forward()}><ChevronRight class="size-5" /></IconButton>
	</div>

	<div class="flex items-center gap-2">
		<IconButton
			label="Home"
			href="/"
			aria-current={page.url.pathname === "/" ? "page" : undefined}
			class="bg-secondary aria-[current=page]:text-foreground size-11"
		>
			<House class="size-5" />
		</IconButton>
		<form
			role="search"
			onsubmit={(event) => {
				event.preventDefault();
				openSearch();
			}}
			class="bg-secondary focus-within:ring-ring/60 flex h-11 min-w-0 flex-1 items-center gap-3 rounded-full pr-1.5 pl-4 ring-2 ring-transparent transition duration-200"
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
		{#if player.signedIn}
			<span class="flex items-center gap-2 text-sm font-medium whitespace-nowrap">
				<span class="bg-primary size-2 rounded-full" aria-hidden="true"></span>Signed in
			</span>
			<IconButton label="Sign out" onclick={() => run(signOut)}><LogOut /></IconButton>
		{:else}
			<Button class="hover:bg-primary-active rounded-full px-4" onclick={() => run(signIn)}>
				<LogIn />Sign in
			</Button>
		{/if}
	</div>
</header>
