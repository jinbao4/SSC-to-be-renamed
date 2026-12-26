<script lang="ts">
	/** Holds the space of rows that aren't built yet, and asks for them just before they're seen. */
	let { rows, height, more }: { rows: number; height: number; more: () => void } = $props();
	let space = $state<HTMLElement>();
	let observer = $state.raw<IntersectionObserver>();

	$effect(() => {
		if (!space) return;
		// The page scrolls inside an element, so margins need that element as the root.
		let root = space.parentElement;
		while (root && !/auto|scroll/.test(getComputedStyle(root).overflowY)) root = root.parentElement;
		const made = new IntersectionObserver((seen) => {
			if (seen.at(-1)?.isIntersecting) more();
		}, { root, rootMargin: "1200px 0px" });
		observer = made;
		return () => made.disconnect();
	});

	// It only reports changes, so start over each time in case it's still in view.
	$effect(() => {
		void rows;
		if (!space || !observer || rows <= 0) return observer?.disconnect();
		observer.unobserve(space);
		observer.observe(space);
	});
</script>

<!-- Stays when it's empty. Taking it out before the last rows are in would move the page. -->
<li bind:this={space} aria-hidden="true" style:height="{Math.max(0, rows) * height}px"></li>
