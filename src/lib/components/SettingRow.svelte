<script lang="ts">
	import { onMount, type Snippet } from "svelte";
	import ArrowUpRight from "@lucide/svelte/icons/arrow-up-right";
	import { toast } from "svelte-sonner";
	import { changeStartup, desktop, errorText, openSpotifySettings, setSpotifyPlaybackCapture, startupEnabled } from "$lib/api";
	import { Button } from "$lib/components/ui/button";
	import * as Select from "$lib/components/ui/select";
	import { choices, preferences, type Choice } from "$lib/preferences.svelte";
	import type { Setting } from "$lib/spotifySettings";
	import ProxySettings from "$lib/components/ProxySettings.svelte";

	let { setting, children }: { setting: Setting; children?: Snippet } = $props();
	const id = $props.id();
	const name = $derived(setting.preference);
	const checked = $derived(name ? preferences.values[name] : preferences.privateSession);
	const choice = $derived(setting.choice);
	let busy = $state(false);

	onMount(() => {
		if (choice !== "startup" || !desktop()) return;
		busy = true;
		void startupEnabled().then((enabled) => {
			if (!enabled) preferences.choose("startup", "No");
			else if (preferences.values.startup === "No") preferences.choose("startup", "Yes");
		}).catch((error) => toast.error(errorText(error))).finally(() => busy = false);
	});

	async function select(key: Choice, value: string) {
		if (!value || busy || value === preferences.values[key]) return;
		busy = true;
		try {
			if (key === "startup") await changeStartup(value !== "No");
			preferences.choose(key, value);
		} catch (error) {
			toast.error(errorText(error));
		} finally {
			busy = false;
		}
	}

	async function togglePreference() {
		if (!name) return;
		if (name !== "spotifyPlaybackCapture" || !desktop()) {
			preferences.toggle(name);
			return;
		}
		busy = true;
		try {
			await setSpotifyPlaybackCapture(!checked);
			preferences.toggle(name);
		} catch (error) {
			toast.error(errorText(error));
		} finally {
			busy = false;
		}
	}
</script>

<div class="flex min-h-15 flex-wrap items-center justify-between gap-x-4 gap-y-2 py-3">
	<div class="min-w-0 flex-1 basis-40">
		<p class="text-sm font-medium" id="{id}-label">{setting.label}</p>
		{#if setting.detail}<p id="{id}-detail" class="text-muted-foreground mt-0.5 text-sm leading-5">{setting.detail}</p>{/if}
	</div>
	{#if children}
		{@render children()}
	{:else if choice}
		<Select.Root type="single" value={preferences.values[choice]} disabled={busy || (choice === "startup" && !desktop())}
			onValueChange={(value) => choice && void select(choice, value)}>
			<Select.Trigger aria-labelledby="{id}-label" size="sm">{preferences.values[choice]}</Select.Trigger>
			<Select.Content align="end">
				{#each choices[choice] as value}
					<Select.Item {value} label={value} />
				{/each}
			</Select.Content>
		</Select.Root>
	{:else if setting.action === "spotify"}
		<Button variant="secondary" size="sm" onclick={() => openSpotifySettings().catch((error) => toast.error(errorText(error)))}>
			Open Spotify <ArrowUpRight />
		</Button>
	{:else if setting.action === "proxy"}
		<ProxySettings />
	{:else if name || setting.action === "private"}
		<button
			role="switch"
			disabled={busy}
			aria-checked={checked}
			aria-labelledby="{id}-label"
			aria-describedby={setting.detail ? `${id}-detail` : undefined}
			onclick={() => {
				if (name) void togglePreference();
				else preferences.privateSession = !preferences.privateSession;
			}}
			class="bg-muted-foreground/50 aria-checked:bg-primary focus-visible:ring-ring/50 group flex h-6 w-11 shrink-0 items-center rounded-md p-1 transition-colors duration-200 outline-none focus-visible:ring-3"
		>
			<span class="group-aria-checked:bg-primary-foreground size-4 rounded-[5px] bg-white shadow transition-transform duration-200 group-aria-checked:translate-x-5"></span>
		</button>
	{:else}
		<span class="text-muted-foreground text-sm">{setting.value}</span>
	{/if}
</div>
