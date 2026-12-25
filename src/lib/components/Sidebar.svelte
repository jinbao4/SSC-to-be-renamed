<script lang="ts">
	import { page } from "$app/state";
	import { House, LogIn, MicVocal, Search } from "@lucide/svelte";
	import { errorText, signIn, signOut } from "$lib/api";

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

<nav class="bg-sidebar flex w-48 shrink-0 flex-col gap-1 border-r p-3">
	<p class="px-3 py-2 text-lg font-semibold">SSC</p>
	<button
		class="hover:bg-sidebar-accent flex items-center gap-3 rounded-md px-3 py-2 text-left text-sm"
		onclick={login}
	>
		<LogIn class="size-4" />Sign in to Spotify
	</button>
	<button
		class="hover:bg-sidebar-accent flex items-center gap-3 rounded-md px-3 py-2 text-left text-sm"
		onclick={logout}
	>
		<LogIn class="size-4 rotate-180" />Sign out
	</button>
	{#if authError}
		<p role="alert" class="text-destructive px-3 text-xs">{authError}</p>
	{/if}
	{#each links as { href, label, icon: Icon } (href)}
		<a
			{href}
			aria-current={page.url.pathname === href ? "page" : undefined}
			class="hover:bg-sidebar-accent aria-[current=page]:bg-sidebar-accent flex items-center gap-3 rounded-md px-3 py-2 text-sm"
		>
			<Icon class="size-4" />{label}
		</a>
	{/each}
</nav>
