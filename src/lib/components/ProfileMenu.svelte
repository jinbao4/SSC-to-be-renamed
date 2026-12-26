<script lang="ts">
	import { goto } from "$app/navigation";
	import LogOut from "@lucide/svelte/icons/log-out";
	import Settings2 from "@lucide/svelte/icons/settings-2";
	import { errorText, signOut } from "$lib/api";
	import ProfileAvatar from "$lib/components/ProfileAvatar.svelte";
	import SpotifyIcon from "$lib/components/SpotifyIcon.svelte";
	import * as Menu from "$lib/components/ui/dropdown-menu";
	import { player } from "$lib/player.svelte";
	import { spotifyData } from "$lib/spotifyData.svelte";

	async function logout() {
		try {
			await signOut();
			spotifyData.forget();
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
	<Menu.Content align="end" class="w-60">
		<div class="flex items-center gap-3 px-2.5 py-2">
			<ProfileAvatar />
			<div class="min-w-0">
				<p class="truncate text-sm font-semibold">{spotifyData.profile?.name ?? (player.signedIn ? "Spotify account" : "Guest")}</p>
				<p class="text-muted-foreground text-xs">{player.signedIn ? "Connected to Spotify" : "Signed out"}</p>
			</div>
		</div>
		<Menu.Separator />
		<Menu.Item onSelect={() => void goto("/settings")}><SpotifyIcon />Spotify settings</Menu.Item>
		<Menu.Item onSelect={() => void goto("/settings?tab=ssc")}><Settings2 />Marble settings</Menu.Item>
		{#if player.signedIn}
			<Menu.Separator />
			<Menu.Item onSelect={() => void logout()}><LogOut />Sign out</Menu.Item>
		{/if}
	</Menu.Content>
</Menu.Root>
