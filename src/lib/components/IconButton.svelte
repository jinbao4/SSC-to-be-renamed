<script lang="ts">
	import { mergeProps } from "bits-ui";
	import { Button, type ButtonProps } from "$lib/components/ui/button";
	import * as Tooltip from "$lib/components/ui/tooltip";
	import { cn } from "$lib/utils";

	let { label, class: className, children, ...rest }: ButtonProps & { label: string } = $props();
</script>

<Tooltip.Root>
	<Tooltip.Trigger>
		{#snippet child({ props })}
			<Button
				variant="ghost"
				size="icon"
				aria-label={label}
				{...mergeProps(props, rest)}
				class={cn(
					"text-muted-foreground aria-pressed:text-primary rounded-full transition duration-200 active:scale-95",
					className,
				)}
			>
				{@render children?.()}
			</Button>
		{/snippet}
	</Tooltip.Trigger>
	<Tooltip.Content sideOffset={6}>{label}</Tooltip.Content>
</Tooltip.Root>
