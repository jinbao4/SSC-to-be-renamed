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

export interface LyricWord {
	text: string;
	/** Sung behind the main voice. Lyrics put these words in brackets. */
	backing: boolean;
	startMs: number;
	ms: number;
}

// A usual time for one short syllable, for when a song has too few lines to tell.
const BEAT_MS = 230;
// Singers breathe before the next line, so its words end a little early.
const BREATH = 0.86;

/** How long a word takes to sing compared with one short syllable, and how much of that is stretching. */
function weigh(word: string) {
	const letters = word.match(/\p{L}/gu)?.length ?? 0;
	const spoken = word.toLowerCase().replace(/(\p{L})\1{2,}/gu, "$1");
	const vowels = spoken.match(/[aeiouyà-æè-ïò-öù-ý]+/g)?.length ?? 0;
	const silent = vowels > 1 && /[^aeiouyl]e\W*$/.test(spoken) ? 1 : 0;
	const syllables = Math.max(1, vowels ? vowels - silent : letters / 3);
	// "ohhhh", "yeaaah", "go-o-o" and "stay~" are written the way they're sung.
	let stretch = 0;
	for (const [run] of word.matchAll(/(\p{L})\1{2,}/gu)) stretch += (run.length - 1) * 0.6;
	stretch += (word.match(/-\p{L}(?=-|\W*$)/gu)?.length ?? 0) * 0.6;
	if (/[~…-]\W*$/.test(word)) stretch += 1;
	return { weight: syllables + Math.min(stretch, 5) + (/[,.!?;:]$/.test(word) ? 0.3 : 0), stretch };
}

/**
 * How fast this song is sung, as milliseconds for one short syllable. Lines that run
 * straight into the next one show it best, so it's taken from the quicker lines.
 */
export function singingPace(lines: LyricLine[]): number {
	const paces = lines.slice(0, -1).flatMap((line, i) => {
		const weight = line.text.split(/\s+/).filter(Boolean).reduce((sum, word) => sum + weigh(word).weight, 0);
		return weight >= 3 ? [((lines[i + 1].timeMs - line.timeMs) * BREATH) / weight] : [];
	}).sort((a, b) => a - b);
	if (paces.length < 4) return BEAT_MS;
	return Math.min(380, Math.max(90, paces[Math.floor(paces.length * 0.35)]));
}

/**
 * Times each word of a line. LRC only times whole lines, so this is an estimate: longer and
 * stretched words take longer. The line keeps to the song's pace and always ends before the
 * next one. Only time left over is used to hold a word.
 */
export function timeWords(line: LyricLine, nextMs: number, beatMs = BEAT_MS): LyricWord[] {
	let depth = 0;
	const words = line.text.split(/\s+/).filter(Boolean).map((raw) => {
		const opens = raw.match(/[(（]/g)?.length ?? 0;
		const closes = raw.match(/[)）]/g)?.length ?? 0;
		const backing = depth > 0 || /^\W*[(（]/.test(raw);
		depth = Math.max(0, depth + opens - closes);
		return { text: backing ? raw.replace(/[()（）]/g, "") : raw, backing, ...weigh(raw) };
	}).filter((word) => word.text);
	if (!words.length) return [];

	const total = words.reduce((sum, word) => sum + word.weight, 0);
	const room = Math.max(0, (nextMs - line.timeMs) * BREATH);
	const sung = Math.min(room, total * beatMs);
	const stretched = words.reduce((best, word) => (word.stretch > best.stretch ? word : best));
	const held = stretched.stretch ? stretched : (words.findLast((word) => !word.backing) ?? words[words.length - 1]);
	const hold = Math.min((room - sung) * 0.6, held.stretch ? 2500 : 900);

	let startMs = line.timeMs;
	return words.map((word) => {
		const ms = (word.weight / total) * sung + (word === held ? hold : 0);
		const timed = { text: word.text, backing: word.backing, startMs, ms };
		startMs += ms;
		return timed;
	});
}

// A line takes a moment to fade in and scroll up, so it starts early to be ready when it's sung.
const LINE_LEAD_MS = 300;
// Light needs a head start too, or a word looks late.
const WORD_LEAD_MS = 100;

/** The line and how many of its words to light up now, and how long until that changes. */
export function cue(lines: LyricLine[], words: LyricWord[][], nowMs: number) {
	const active = activeLine(lines, nowMs + LINE_LEAD_MS);
	const sung = active < 0 ? 0 : words[active].filter((word) => word.startMs <= nowMs + WORD_LEAD_MS).length;
	const nextWord = (words[active]?.[sung]?.startMs ?? Infinity) - WORD_LEAD_MS;
	const nextLine = (lines[active + 1]?.timeMs ?? Infinity) - LINE_LEAD_MS;
	return { active, sung, waitMs: Math.max(0, Math.min(nextWord, nextLine) - nowMs) };
}
