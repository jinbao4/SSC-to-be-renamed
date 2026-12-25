<script lang="ts">
	import { page } from "$app/state";
	import { House, LogIn, LogOut, MicVocal, Search } from "@lucide/svelte";
	import { errorText, signIn, signOut } from "$lib/api";
	import { player } from "$lib/player.svelte";

	let authError = $state("");
	const links = [
		{ href: "/", label: "Home", icon: House },
		{ href: "/search", label: "Search", icon: Search },
		{ href: "/lyrics", label: "Lyrics", icon: MicVocal },
	];

	async function login() {
		authError = "";
		try {
			await signIn();
		} catch (error) {
			authError = errorText(error);
		}
	}

	async function logout() {
		authError = "";
		try {
			await signOut();
		} catch (error) {
			authError = errorText(error);
		}
	}
</script>

<nav class="bg-sidebar flex w-60 shrink-0 flex-col gap-4 p-3 text-sidebar-foreground">
	<p class="text-primary px-3 pt-2 text-2xl font-bold tracking-tight">SSC</p>

	<div class="flex flex-col gap-1">
		{#each links as { href, label, icon: Icon } (href)}
			<a
				{href}
				aria-current={page.url.pathname === href ? "page" : undefined}
				class="flex items-center gap-4 rounded-md px-3 py-2 text-sm font-semibold text-muted-foreground transition-colors hover:text-foreground aria-[current=page]:text-foreground"
			>
				<Icon class="size-5" />{label}
			</a>
		{/each}
	</div>

	<div class="mt-auto flex flex-col gap-2 border-t border-white/10 pt-3">
		<!-- Signed-in status: reflects whether SSC holds a usable identity. -->
		<div class="flex items-center gap-2 px-3 py-1 text-sm">
			<span
				class="size-2.5 rounded-full {player.signedIn ? 'bg-primary' : 'bg-muted-foreground/50'}"
				aria-hidden="true"
			></span>
			<span class={player.signedIn ? "font-medium text-foreground" : "text-muted-foreground"}>
				{player.signedIn ? "Signed in to Spotify" : "Not signed in"}
			</span>
		</div>

		{#if player.signedIn}
			<button
				class="flex items-center gap-3 rounded-full px-3 py-2 text-left text-sm font-semibold text-muted-foreground transition-colors hover:text-foreground"
				onclick={logout}
			>
				<LogOut class="size-4" />Sign out
			</button>
		{:else}
			<button
				class="bg-primary text-primary-foreground flex items-center justify-center gap-2 rounded-full px-3 py-2 text-sm font-semibold transition-transform hover:scale-[1.02]"
				onclick={login}
			>
				<LogIn class="size-4" />Sign in to Spotify
			</button>
		{/if}

		{#if authError}
			<p role="alert" class="text-destructive px-3 text-xs">{authError}</p>
		{/if}
	</div>
</nav>
