<script lang="ts">
	import FileUp from "@lucide/svelte/icons/file-up";
	import LayoutGrid from "@lucide/svelte/icons/layout-grid";
	import Palette from "@lucide/svelte/icons/palette";
	import Sparkles from "@lucide/svelte/icons/sparkles";
	import Trash2 from "@lucide/svelte/icons/trash-2";
	import { goto } from "$app/navigation";
	import { toast } from "svelte-sonner";
	import { errorText } from "$lib/api";
	import IconButton from "$lib/components/IconButton.svelte";
	import * as DropdownMenu from "$lib/components/ui/dropdown-menu";
	import { preferences } from "$lib/preferences.svelte";
	import type { Theme } from "$lib/theme";
	import { builtIn, spicetify, themes } from "$lib/themes.svelte";

	let input = $state<HTMLInputElement>();
	const community = $derived(spicetify.find((t) => t.name === themes.current));
	const removable = $derived(themes.imported.some((t) => t.name === themes.current));

	async function importFile() {
		const file = input?.files?.[0];
		if (!file) return;
		try {
			const added = themes.import(await file.text());
			toast.success(added ? `Added ${added} ${added === 1 ? "theme" : "themes"}` : "You already have this theme", {
				description: `Now using ${themes.current}`,
			});
		} catch (error) {
			toast.error(errorText(error));
		}
		// Lets the same file be picked again after editing it.
		if (input) input.value = "";
	}
</script>

{#snippet item(theme: Theme)}
	<DropdownMenu.RadioItem value={theme.name}>
		<!-- Marble's own colours live in app.css, so its swatch repeats them. -->
		<span
			class="border-foreground/20 grid size-5 shrink-0 place-items-center rounded-md border"
			style:background={theme.colors.main ?? "#121212"}
			aria-hidden="true"
		>
			<span
				class="size-2 rounded-[3px]"
				style:background={theme.colors.button ?? theme.colors.accent ?? theme.colors.text ?? "#1ed760"}
			></span>
		</span>
		<span class="truncate">{theme.name}</span>
	</DropdownMenu.RadioItem>
{/snippet}

<input bind:this={input} type="file" accept=".ini" class="hidden" aria-label="Theme file" onchange={importFile} />

<DropdownMenu.Root>
	<DropdownMenu.Trigger>
		{#snippet child({ props })}
			<IconButton label="Theme" size="icon-lg" {...props}><Palette /></IconButton>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end" class="w-64 outline-none">
		<DropdownMenu.RadioGroup value={themes.current} onValueChange={(name) => themes.select(name)}>
			<DropdownMenu.Label>Themes</DropdownMenu.Label>
			{#each builtIn as theme (theme.name)}{@render item(theme)}{/each}
			{#if community}{@render item(community)}{/if}
			{#if themes.imported.length}
				<DropdownMenu.Separator />
				<DropdownMenu.Label>Imported</DropdownMenu.Label>
				{#each themes.imported as theme (theme.name)}{@render item(theme)}{/each}
			{/if}
		</DropdownMenu.RadioGroup>
		<DropdownMenu.Separator />
		<DropdownMenu.CheckboxItem
			bind:checked={() => preferences.values.ambience, () => preferences.toggle("ambience")}
		>
			<Sparkles class="text-muted-foreground" />Colour ambience
		</DropdownMenu.CheckboxItem>
		<DropdownMenu.Item onSelect={() => void goto("/themes")}>
			<LayoutGrid />Browse Spicetify themes
		</DropdownMenu.Item>
		<DropdownMenu.Item onSelect={() => input?.click()}>
			<FileUp />Import color.ini…
		</DropdownMenu.Item>
		{#if removable}
			<DropdownMenu.Item onSelect={() => themes.remove(themes.current)}>
				<Trash2 /><span class="truncate">Remove {themes.current}</span>
			</DropdownMenu.Item>
		{/if}
		{#if themes.imported.length > 1}
			<DropdownMenu.Item onSelect={() => themes.remove()}>
				<Trash2 />Remove all imported
			</DropdownMenu.Item>
		{/if}
	</DropdownMenu.Content>
</DropdownMenu.Root>
