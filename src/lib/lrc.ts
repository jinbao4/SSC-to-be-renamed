export interface LyricLine {
	timeMs: number;
	text: string;
}

const STAMP = /\[(\d+):(\d{1,2})(?:[.:](\d{1,3}))?\]/g;

/** Parses LRC text. A line may carry several timestamps. */
export function parseLrc(lrc: string): LyricLine[] {
	const lines: LyricLine[] = [];
	for (const raw of lrc.split(/\r?\n/)) {
		const text = raw.replace(STAMP, "").trim();
		for (const [, min, sec, frac = ""] of raw.matchAll(STAMP)) {
			lines.push({
				timeMs: (Number(min) * 60 + Number(sec)) * 1000 + Number(frac.padEnd(3, "0")),
				text,
			});
		}
	}
	return lines.sort((a, b) => a.timeMs - b.timeMs);
}

/** Index of the line being sung, or -1 before the first. */
export function activeLine(lines: LyricLine[], positionMs: number): number {
	let active = -1;
	for (let i = 0; i < lines.length && lines[i].timeMs <= positionMs; i++) active = i;
	return active;
}

export function formatTime(ms: number): string {
	const total = Math.max(0, Math.floor(ms / 1000));
	return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

/**
 * How many of a line's words have been sung. LRC only times whole lines, so words are
 * spread over the line by length, at no slower than an easy singing pace.
 */
export function sungWords(line: LyricLine, nextMs: number, positionMs: number): number {
	const words = line.text.split(/\s+/).filter(Boolean);
	const total = words.join(" ").length + 1;
	const duration = Math.min((nextMs - line.timeMs) * 0.9, 500 + total * 110);
	const reached = ((positionMs - line.timeMs) / duration) * total;
	let start = 0;
	let sung = 0;
	for (const word of words) {
		if (start > reached) break;
		sung++;
		start += word.length + 1;
	}
	return sung;
}
