<script lang="ts">
	import { goto } from "$app/navigation";
	import { LogOut, Music2, Settings2 } from "@lucide/svelte";
	import { errorText, signOut } from "$lib/api";
	import ProfileAvatar from "$lib/components/ProfileAvatar.svelte";
	import * as Menu from "$lib/components/ui/dropdown-menu";
	import { player } from "$lib/player.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";

	async function logout() {
		try {
			await signOut();
			player.signedOut();
		} catch (error) {
			player.error = errorText(error);
		}
	}
</script>

<Menu.Root>
	<Menu.Trigger aria-label="Profile and settings" title="Profile and settings"
		class="focus-visible:ring-ring/50 relative rounded-lg outline-none transition duration-200 hover:brightness-125 focus-visible:ring-3 active:scale-95">
		<ProfileAvatar />
		{#if player.signedIn}
			<span class="bg-primary border-sidebar absolute -right-1 -bottom-1 size-3 rounded-full border-2"></span>
		{/if}
	</Menu.Trigger>
	<Menu.Content align="end" sideOffset={8} class="w-60 rounded-xl p-1.5 shadow-xl">
		<div class="flex items-center gap-3 p-2">
			<ProfileAvatar />
			<div class="min-w-0">
				<p class="truncate text-sm font-semibold">{spotifyData.profile?.name ?? (player.signedIn ? "Spotify account" : "Guest")}</p>
				<p class="text-muted-foreground text-xs">{player.signedIn ? "Connected to Spotify" : "Signed out"}</p>
			</div>
		</div>
		<Menu.Separator />
		<Menu.Item class="gap-3 p-2.5" onSelect={() => void goto("/settings")}><Music2 />Spotify settings</Menu.Item>
		<Menu.Item class="gap-3 p-2.5" onSelect={() => void goto("/settings?tab=ssc")}><Settings2 />SSC settings</Menu.Item>
		{#if player.signedIn}
			<Menu.Separator />
			<Menu.Item class="gap-3 p-2.5" onSelect={() => void logout()}><LogOut />Sign out</Menu.Item>
		{/if}
	</Menu.Content>
</Menu.Root>
