<script lang="ts">
	// A night sky behind the whole window: twinkling stars and the odd shooting star.
	const random = (min: number, max: number) => min + Math.random() * (max - min);
	const stars = Array.from({ length: 130 }, (_, i) => ({
		style: `left:${random(0, 100)}%;top:${random(0, 100)}%;--size:${random(1, 2.6)}px;--bright:${random(0.4, 1)};--time:${random(2.5, 7)}s;--wait:${random(-7, 0)}s`,
		// Only some of them move, which is enough to feel alive and costs less.
		twinkles: i % 2 === 0,
	}));
	const shooting = Array.from({ length: 4 }, (_, i) => ({
		style: `left:${random(25, 105)}%;top:${random(-5, 45)}%;--time:${random(11, 17)}s;--wait:${i * 3.5 + random(0, 2)}s`,
	}));
</script>

<div aria-hidden="true" class="sky pointer-events-none absolute inset-0 -z-10 overflow-hidden">
	{#each stars as star, i (i)}<span class={["star", { twinkles: star.twinkles }]} style={star.style}></span>{/each}
	{#each shooting as star, i (i)}<span class="shooting" style={star.style}></span>{/each}
</div>

<style>
	.sky {
		background: linear-gradient(var(--spice-sidebar-alt, var(--sidebar)), var(--sidebar));
	}
	.star {
		position: absolute;
		width: var(--size);
		height: var(--size);
		border-radius: 50%;
		background: var(--spice-star, #fff);
		box-shadow: 0 0 calc(var(--size) * 2) var(--spice-star-glow, #fff);
		opacity: var(--bright);
	}
	.shooting {
		position: absolute;
		width: 9rem;
		height: 2px;
		border-radius: 2px;
		background: linear-gradient(90deg, var(--spice-shooting-star, #fff), transparent);
		opacity: 0;
		rotate: -35deg;
	}
	@media (prefers-reduced-motion: no-preference) {
		.twinkles {
			animation: twinkle var(--time) var(--wait) ease-in-out infinite;
		}
		.shooting {
			animation: shoot var(--time) var(--wait) linear infinite;
		}
	}
	@keyframes twinkle {
		50% {
			opacity: 0.12;
		}
	}
	/* Crosses the sky in the first tenth of each round, then waits. */
	@keyframes shoot {
		0% {
			opacity: 0;
			transform: translateX(0);
		}
		2% {
			opacity: 1;
		}
		10%,
		100% {
			opacity: 0;
			transform: translateX(-60rem);
		}
	}
</style>
