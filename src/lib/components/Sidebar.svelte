<script lang="ts">
	import { page } from "$app/state";
	import { House, MicVocal, Search } from "@lucide/svelte";

	const links = [
		{ href: "/", label: "Home", icon: House },
		{ href: "/search", label: "Search", icon: Search },
		{ href: "/lyrics", label: "Lyrics", icon: MicVocal },
	];
</script>

<nav class="bg-sidebar flex w-48 shrink-0 flex-col gap-1 border-r p-3">
	<p class="px-3 py-2 text-lg font-semibold">SSC</p>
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
