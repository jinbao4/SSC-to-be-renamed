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
