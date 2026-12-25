<script lang="ts">
	import { onMount } from "svelte";
	import { toast } from "svelte-sonner";
	import { desktop, errorText, proxySettings, type ProxyConfig } from "$lib/api";
	import { Button } from "$lib/components/ui/button";
	import * as Select from "$lib/components/ui/select";

	const kinds: ProxyConfig["kind"][] = ["System", "No proxy", "HTTP", "SOCKS4", "SOCKS5"];
	let kind = $state<ProxyConfig["kind"]>("System");
	let address = $state("");
	let saved = $state<ProxyConfig>();
	let busy = $state(false);
	const custom = $derived(kind !== "System" && kind !== "No proxy");
	const dirty = $derived(saved && (saved.kind !== kind || (custom && saved.address !== address.trim())));

	async function update(config?: ProxyConfig) {
		busy = true;
		try {
			saved = await proxySettings(config);
			({ kind, address } = saved);
			if (config) toast.success("Proxy settings saved");
		} catch (error) {
			toast.error(errorText(error));
		} finally {
			busy = false;
		}
	}
	onMount(() => { if (desktop()) void update(); });
</script>

<form class="flex flex-wrap items-center justify-end gap-2" onsubmit={(e) => {
	e.preventDefault();
	if (dirty && !busy) void update({ kind, address: custom ? address.trim() : "" });
}}>
	<Select.Root type="single" bind:value={kind} disabled={!saved || busy}>
		<Select.Trigger aria-label="Proxy type" size="sm">{kind}</Select.Trigger>
		<Select.Content align="end">
			{#each kinds as value (value)}<Select.Item {value} label={value} />{/each}
		</Select.Content>
	</Select.Root>
	{#if custom}
		<input aria-label="Proxy host and port" required maxlength="255" disabled={busy} class="bg-secondary focus-visible:ring-ring/50 h-8 w-36 rounded-lg px-3 text-sm outline-none focus-visible:ring-3" placeholder="localhost:8080" bind:value={address} />
	{/if}
	{#if dirty}<Button type="submit" size="sm" disabled={busy}>Apply</Button>{/if}
</form>
