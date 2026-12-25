import type { Track } from "./types";

export const isLocal = (uri?: string) => !!uri?.startsWith("blob:");

class LocalFiles {
	tracks = $state<Track[]>([]);
	#added = new Set<string>();

	add(files: FileList) {
		for (const file of files) {
			const key = JSON.stringify([file.name, file.size, file.lastModified]);
			if (this.#added.has(key)) continue;
			this.#added.add(key);
			this.tracks.push({
				uri: URL.createObjectURL(file),
				title: file.name.replace(/\.[^.]+$/, ""),
				artist: "Local file", album: "", durationMs: 0, artwork: null,
			});
		}
	}
}
export const localFiles = new LocalFiles();
