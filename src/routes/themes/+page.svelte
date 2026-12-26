<script lang="ts">
	import Check from "@lucide/svelte/icons/check";
	import Search from "@lucide/svelte/icons/search";
	import Sparkles from "@lucide/svelte/icons/sparkles";
	import { Input } from "$lib/components/ui/input";
	import { themeVars, type Theme } from "$lib/theme";
	import { builtIn, spicetify, themes } from "$lib/themes.svelte";

	let query = $state("");

	// Marble's own colours live in app.css, so its preview repeats them.
	const ssc = {
		main: "#121212",
		text: "#ffffff",
		subtext: "#b3b3b3",
		sidebar: "#000000",
		player: "#000000",
		card: "#181818",
		button: "#1ed760",
	};

	const label = (theme: Theme) => theme.name.split(" / ").at(-1);

	const sections = $derived.by(() => {
		const all = [
			{ title: "Marble", items: builtIn },
			{ title: "Imported", items: themes.imported },
			...[...Map.groupBy(spicetify, (theme) => theme.name.split(" / ")[0])].map(
				([title, items]) => ({ title, items }),
			),
		];
		const words = query.toLowerCase().split(/\s+/).filter(Boolean);
		return all
			.map(({ title, items }) => ({
				title,
				items: items.filter((theme) => {
					const name = `${title} ${theme.name}`.toLowerCase();
					return words.every((word) => name.includes(word));
				}),
			}))
			.filter(({ items }) => items.length);
	});

	function preview(theme: Theme) {
		const vars = themeVars(theme.colors.main ? theme.colors : ssc);
		return Object.entries(vars)
			.map(([key, value]) => `${key}:${value}`)
			.join(";");
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4">
	<div>
		<h1 class="text-3xl font-bold tracking-tight">Themes</h1>
		<p class="text-muted-foreground mt-1 text-sm">Spicetify’s community themes, with their colours and their look. Click one to use it.</p>
	</div>
	<label class="relative w-full max-w-64">
		<Search class="text-muted-foreground absolute top-1/2 left-3 size-4 -translate-y-1/2" />
		<Input type="search" placeholder="Find a theme" aria-label="Find a theme" class="h-10 rounded-lg pl-9" bind:value={query} />
	</label>
</div>

{#each sections as section (section.title)}
	<section class="mt-8" aria-label={section.title}>
		<h2 class="mb-3 flex items-center gap-2 text-lg font-semibold">
			{section.title}
			{#if section.title === "Starry Night" || section.title === "Turntable"}
				<span class="bg-primary/15 text-primary flex items-center gap-1 rounded-md px-2 py-0.5 text-xs font-medium"><Sparkles class="size-3" />Animated</span>
			{/if}
		</h2>
		<div class="grid grid-cols-[repeat(auto-fill,minmax(9.5rem,1fr))] gap-4">
			{#each section.items as theme (theme.name)}
				<button
					aria-pressed={theme.name === themes.current}
					aria-label={theme.name}
					onclick={() => themes.select(theme.name)}
					class="group focus-visible:ring-ring/50 rounded-xl text-left outline-none focus-visible:ring-3"
				>
					<span
						style={preview(theme)}
						class="border-foreground/10 group-aria-pressed:outline-primary flex aspect-[16/10] flex-col gap-1 overflow-hidden rounded-xl border bg-(--spice-sidebar) p-1.5 outline-2 outline-offset-2 outline-transparent transition duration-200 group-hover:scale-[1.02]"
					>
						<span class="flex min-h-0 flex-1 gap-1">
							<span class="flex w-1/4 flex-col gap-1 rounded-md bg-(--spice-main) p-1.5">
								<span class="h-1 rounded-sm bg-(--spice-subtext)"></span>
								<span class="h-1 w-2/3 rounded-sm bg-(--spice-subtext)"></span>
							</span>
							<span class="flex flex-1 flex-col gap-1.5 rounded-md bg-(--spice-main) p-2">
								<span class="h-1.5 w-3/5 rounded-sm bg-(--spice-text)"></span>
								<span class="h-1 w-2/5 rounded-sm bg-(--spice-subtext)"></span>
								<span class="mt-auto size-4 rounded-[5px] bg-(--spice-button)"></span>
							</span>
						</span>
						<span class="flex h-2.5 items-center justify-center rounded-sm bg-(--spice-player)">
							<span class="h-0.5 w-1/3 rounded-sm bg-(--spice-button)"></span>
						</span>
					</span>
					<span class="mt-2 flex items-center gap-1.5 text-sm font-medium">
						<span class="truncate">{label(theme)}</span>
						<Check class="text-primary hidden size-4 shrink-0 group-aria-pressed:block" />
					</span>
				</button>
			{/each}
		</div>
	</section>
{:else}
	<p class="text-muted-foreground mt-10 text-sm" role="status">No themes match “{query}”.</p>
{/each}
