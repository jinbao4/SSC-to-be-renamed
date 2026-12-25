import type { Playlist, Track } from "./types";

// A playlist can contain the same recording more than once. A queue entry
// identifies the occurrence, and keeps its original playlist row when moved.
export interface QueueItem {
	id: number;
	track: Track;
	sourceIndex: number | null;
}

let nextId = 0;
function entry(track: Track, sourceIndex: number | null): QueueItem {
	return { id: ++nextId, track, sourceIndex };
}

function insert<T>(list: readonly T[], at: number, extra: T[]) {
	return [...list.slice(0, at), ...extra, ...list.slice(at)];
}

/** Immutable snapshots. Stepping shares the arrays even for large playlists. */
export class Queue {
	constructor(
		readonly items: readonly QueueItem[] = [],
		readonly cursor = 0,
		readonly original: readonly QueueItem[] | null = null,
		readonly playlist: Playlist | null = null,
		readonly uri = "",
	) {}

	static from(tracks: Track[], at: number, uri: string, playlist: Playlist | null = null) {
		return new Queue(tracks.map((track, index) => entry(track, index)), at, null, playlist, uri);
	}

	get current() { return this.items[this.cursor]; }
	get shuffled() { return this.original !== null; }
	get remaining() { return Math.max(0, this.items.length - this.cursor - 1); }

	at(cursor: number) {
		return this.items[cursor] ? new Queue(this.items, cursor, this.original, this.playlist, this.uri) : this;
	}

	adjacent(direction: -1 | 1, repeat: boolean) {
		const cursor = this.cursor + direction;
		if (this.items[cursor]) return cursor;
		if (!repeat || !this.items.length) return -1;
		return direction === 1 ? 0 : this.items.length - 1;
	}

	toggleShuffle() {
		const current = this.current;
		if (!current || this.items.length < 2) return this;
		if (this.original) {
			return new Queue(this.original, this.original.indexOf(current), null, this.playlist, this.uri);
		}
		const order = this.items.filter((item) => item !== current);
		for (let i = order.length - 1; i > 0; i--) {
			const j = Math.floor(Math.random() * (i + 1));
			[order[i], order[j]] = [order[j], order[i]];
		}
		return new Queue([current, ...order], 0, this.items, this.playlist, this.uri);
	}

	add(tracks: Track[], next = false) {
		const extra = tracks.map((track) => entry(track, null));
		const addTo = (items: readonly QueueItem[]) =>
			insert(items, next ? items.indexOf(this.current) + 1 : items.length, extra);
		return new Queue(addTo(this.items), this.cursor, this.original && addTo(this.original), this.playlist, this.uri);
	}

	move(from: number, to: number) {
		if (from <= this.cursor || to <= this.cursor || !this.items[from] || !this.items[to] || from === to) return this;
		const items = [...this.items];
		const [item] = items.splice(from, 1);
		items.splice(to, 0, item);
		return new Queue(items, this.cursor, this.original, this.playlist, this.uri);
	}

	remove(at: number) {
		const item = this.items[at];
		if (at <= this.cursor || !item) return this;
		const omit = (list: readonly QueueItem[]) => list.filter((candidate) => candidate !== item);
		return new Queue(omit(this.items), this.cursor, this.original && omit(this.original), this.playlist, this.uri);
	}

	clearUpcoming() {
		const items = this.items.slice(0, this.cursor + 1);
		const kept = new Set(items);
		return new Queue(items, this.cursor, this.original?.filter((item) => kept.has(item)) ?? null, this.playlist, this.uri);
	}

	/** Rebuild unique entries from a validated snapshot in play order. */
	static restore(
		rows: {track: Track; sourceIndex: number | null}[], cursor: number, order: number[] | null,
		playlist: Playlist | null, uri: string,
	) {
		const items = rows.map((row) => entry(row.track, row.sourceIndex));
		return new Queue(items, cursor, order?.map((i) => items[i]) ?? null, playlist, uri);
	}
}
