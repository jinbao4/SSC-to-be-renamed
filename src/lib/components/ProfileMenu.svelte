<script lang="ts">
	import { goto } from "$app/navigation";
	import { LogOut, Settings2 } from "@lucide/svelte";
	import { errorText, signOut } from "$lib/api";
	import ProfileAvatar from "$lib/components/ProfileAvatar.svelte";
	import SpotifyIcon from "$lib/components/SpotifyIcon.svelte";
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
	<Menu.Trigger aria-label="Profile and settings" title={spotifyData.profile?.name ?? "Profile and settings"}
		class="hover:ring-foreground/20 aria-expanded:ring-foreground/30 focus-visible:ring-ring/50 rounded-lg ring-2 ring-transparent outline-none transition duration-200 active:scale-95">
		<ProfileAvatar />
	</Menu.Trigger>
	<Menu.Content align="end" sideOffset={8} class="w-56 rounded-xl p-1.5 shadow-xl">
		<div class="flex items-center gap-3 p-2">
			<ProfileAvatar />
			<div class="min-w-0">
				<p class="truncate text-sm font-semibold">{spotifyData.profile?.name ?? (player.signedIn ? "Spotify account" : "Guest")}</p>
				<p class="text-muted-foreground text-xs">{player.signedIn ? "Connected to Spotify" : "Signed out"}</p>
			</div>
		</div>
		<Menu.Separator />
		<Menu.Item class="[&_svg]:text-muted-foreground gap-3 p-2" onSelect={() => void goto("/settings")}><SpotifyIcon />Spotify settings</Menu.Item>
		<Menu.Item class="[&_svg]:text-muted-foreground gap-3 p-2" onSelect={() => void goto("/settings?tab=ssc")}><Settings2 />SSC settings</Menu.Item>
		{#if player.signedIn}
			<Menu.Separator />
			<Menu.Item class="[&_svg]:text-muted-foreground gap-3 p-2" onSelect={() => void logout()}><LogOut />Sign out</Menu.Item>
		{/if}
	</Menu.Content>
</Menu.Root>
