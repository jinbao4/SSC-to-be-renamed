import { LIKED_URI } from "./collection";
import { Queue, type QueueItem } from "./queue";
import type { Playlist, Track } from "./types";

const CONTENT = "ssc:queue:v1";
const PROGRESS = "ssc:position:v1";
const MAX_ITEMS = 10_000;
const MAX_BYTES = 3_000_000;
const MAX_DURATION = 24 * 60 * 60 * 1000;
type Row = Pick<QueueItem, "track" | "sourceIndex">;
type Playback = { queue: Queue; repeat: boolean; positionMs: number };

function text(value: unknown, max: number) {
	return typeof value === "string" && value.length <= max;
}

function picture(value: unknown) {
	if (typeof value !== "string" || value.length > 2048) return null;
	try {
		const url = new URL(value);
		if (url.protocol === "https:" && !url.username && !url.password &&
			/(^|\.)(scdn\.co|spotifycdn\.com)$/.test(url.hostname)) {
			return url.origin + url.pathname;
		}
	} catch { /* An unavailable cover should not prevent restoring a queue. */ }
	return null;
}

// Persist display fields only. Local files, network locations for audio,
// session material, and the user's play/pause intent never go into storage.
function song(track: Track): Track | null {
	if (!track || !text(track.uri, 128) || !/^spotify:(?:track|episode):[a-zA-Z0-9]+$/.test(track.uri) ||
		!text(track.title, 1024) || !text(track.artist, 2048) || !text(track.album, 1024) ||
		!Number.isSafeInteger(track.durationMs) || track.durationMs < 0 || track.durationMs > MAX_DURATION) return null;
	const artists = Array.isArray(track.artists) ? track.artists
		.filter((a) => typeof a?.uri === "string" && /^spotify:artist:[a-zA-Z0-9]{1,64}$/.test(a.uri) && text(a.name, 1024))
		.map(({ uri, name }) => ({ uri, name })) : [];
	const albumUri = typeof track.albumUri === "string" && /^spotify:album:[a-zA-Z0-9]{1,64}$/.test(track.albumUri)
		? track.albumUri : null;
	return {
		...(artists.length && new Set(artists.map((a) => a.uri)).size === artists.length ? { artists } : {}),
		...(albumUri ? { albumUri } : {}),
		uri: track.uri, title: track.title, artist: track.artist, album: track.album,
		durationMs: track.durationMs, artwork: picture(track.artwork), explicit: track.explicit === true,
	};
}

function origin(uri: unknown): string {
	if (uri === LIKED_URI) return uri;
	return typeof uri === "string" && /^spotify:(?:playlist|artist|album|show):[a-zA-Z0-9]{1,128}$/.test(uri) ? uri : "";
}

function source(playlist: Playlist | null, uri: string): Playlist | null {
	if (uri === LIKED_URI && playlist?.uri === uri) return { uri, name: "Liked Songs", description: "", image: "/liked-songs.svg" };
	if (!uri.startsWith("spotify:playlist:") || !playlist || playlist.uri !== uri || !text(playlist.name, 512)) return null;
	return { uri, name: playlist.name, description: "", image: picture(playlist.image) };
}

function validIndex(i: number, size: number) {
	return Number.isSafeInteger(i) && i >= 0 && i < size;
}

function progress(ms: number, track: Track) {
	if (!Number.isFinite(ms) || ms < 0) return 0;
	if (track.durationMs && ms >= track.durationMs) return 0;
	return Math.min(MAX_DURATION, Math.round(ms));
}

function encode(queue: Queue, owner: string) {
	const rows: Row[] = [];
	const indices = new Map<QueueItem, number>();
	for (const item of queue.items) {
		const track = song(item.track);
		if (!track) continue;
		if (rows.length >= MAX_ITEMS) return null;
		indices.set(item, rows.length);
		rows.push({ track, sourceIndex: item.sourceIndex });
	}
	if (!indices.has(queue.current)) return null;
	const order = queue.original?.flatMap((item) => indices.has(item) ? [indices.get(item)!] : []) ?? null;
	const uri = origin(queue.uri);
	const id = crypto.randomUUID();
	const value = JSON.stringify({ id, owner, rows, order, uri, playlist: source(queue.playlist, uri) });
	if (value.length > MAX_BYTES) return null;
	return { id, indices, value };
}

function decode(owner: string): Playback | null {
	const value = localStorage.getItem(CONTENT);
	const saved = localStorage.getItem(PROGRESS);
	if (!value || !saved || value.length > MAX_BYTES || saved.length > 512) return null;
	const body = JSON.parse(value);
	const point = JSON.parse(saved);
	if (!body || !point || body.owner !== owner || !body.id || point.id !== body.id) return null;
	if (!Array.isArray(body.rows) || body.rows.length > MAX_ITEMS || !validIndex(point.cursor, body.rows.length)) return null;
	const rows: Row[] = [];
	for (const row of body.rows) {
		const track = song(row?.track);
		if (!track || !(row.sourceIndex === null || validIndex(row.sourceIndex, Number.MAX_SAFE_INTEGER))) return null;
		rows.push({ track, sourceIndex: row.sourceIndex });
	}
	const order = body.order;
	if (order !== null && (!Array.isArray(order) || order.length !== rows.length ||
		new Set(order).size !== rows.length || !order.every((i: number) => validIndex(i, rows.length)))) return null;
	const uri = origin(body.uri);
	const queue = Queue.restore(rows, point.cursor, order, source(body.playlist, uri), uri);
	return { queue, repeat: point.repeat === true, positionMs: progress(point.ms, queue.current.track) };
}

/** Keep the infrequently changed queue separate from the small playhead record. */
export class PlaybackMemory {
	#saved?: { owner: string; items: Queue["items"]; id: string; indices: Map<QueueItem, number> };
	#last = "";
	#writtenAt = 0;

	load(owner: string): Playback | null {
		if (!owner) return null;
		try { return decode(owner); } catch { return null; }
	}

	clear() {
		this.#saved = undefined;
		this.#last = "";
		try {
			localStorage.removeItem(PROGRESS);
			localStorage.removeItem(CONTENT);
		} catch { /* Storage is optional. */ }
	}

	save(owner: string, state: Playback, flush = false) {
		const { queue, repeat, positionMs } = state;
		if (!owner || !queue.current) return;
		try {
			const now = Date.now();
			if (this.#saved?.items !== queue.items || this.#saved.owner !== owner) {
				const encoded = encode(queue, owner);
				if (!encoded) {
					this.clear();
					return;
				}
				localStorage.setItem(CONTENT, encoded.value);
				this.#saved = { owner, items: queue.items, id: encoded.id, indices: encoded.indices };
				flush = true;
			}
			if (!flush && now >= this.#writtenAt && now - this.#writtenAt < 5000) return;
			const cursor = this.#saved.indices.get(queue.current);
			if (cursor === undefined) return;
			const data = JSON.stringify({ id: this.#saved.id, cursor, repeat, ms: progress(positionMs, queue.current.track) });
			if (this.#last === data) return;
			localStorage.setItem(PROGRESS, data);
			this.#last = data;
			this.#writtenAt = now;
		} catch {
			// Do not let corrupt or full browser storage stop playback.
			this.clear();
		}
	}
}
