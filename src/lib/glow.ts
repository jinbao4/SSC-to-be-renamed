// The colours behind the app are so soft that a tiny picture stretched up looks the same
// as blurring a full-size cover, for a fraction of the memory.
const SMALL = 24;

let last: { src: string; cover: Promise<HTMLCanvasElement> } | undefined;

function canvas(size: number) {
	const made = document.createElement("canvas");
	made.width = made.height = size;
	const context = made.getContext("2d")!;
	context.imageSmoothingQuality = "high";
	return { made, context };
}

/** A tiny copy of a cover. Every glow shows the same song, so only the last one is kept. */
export function tinyCover(src: string): Promise<HTMLCanvasElement> {
	if (last?.src === src) return last.cover;
	const cover = new Promise<HTMLCanvasElement>((resolve, reject) => {
		const image = new Image();
		image.onload = () => {
			const { made, context } = canvas(SMALL);
			const side = Math.min(image.naturalWidth, image.naturalHeight) || SMALL;
			context.drawImage(image, (image.naturalWidth - side) / 2, (image.naturalHeight - side) / 2, side, side, 0, 0, SMALL, SMALL);
			image.src = "";
			resolve(made);
		};
		image.onerror = () => reject(new Error("The cover didn't load."));
		image.src = src;
	});
	const entry = { src, cover };
	last = entry;
	cover.catch(() => {
		if (last === entry) last = undefined;
	});
	return cover;
}

/**
 * Paints a soft version of the cover. With a corner, such as [0, 1] for the bottom left,
 * it's a round blob of just that part, fading out at the edge.
 */
export function paintGlow(target: HTMLCanvasElement, cover: HTMLCanvasElement, corner?: readonly [number, number]) {
	const part = corner ? SMALL / 3 : SMALL;
	const [x, y] = corner ? corner.map((at) => at * (SMALL - part)) : [0, 0];
	// Doubling in steps smooths it more evenly than one big stretch.
	let size = 6;
	let from = canvas(size);
	from.context.drawImage(cover, x, y, part, part, 0, 0, size, size);
	while (size * 2 < target.width) {
		const next = canvas(size * 2);
		next.context.drawImage(from.made, 0, 0, size * 2, size * 2);
		from = next;
		size *= 2;
	}
	const context = target.getContext("2d");
	if (!context) return;
	const width = target.width;
	context.imageSmoothingQuality = "high";
	context.clearRect(0, 0, width, width);
	context.drawImage(from.made, 0, 0, width, width);
	if (!corner) return;
	const fade = context.createRadialGradient(width / 2, width / 2, 0, width / 2, width / 2, width / 2);
	fade.addColorStop(0.35, "#000");
	fade.addColorStop(1, "#0000");
	context.globalCompositeOperation = "destination-in";
	context.fillStyle = fade;
	context.fillRect(0, 0, width, width);
	context.globalCompositeOperation = "source-over";
}
