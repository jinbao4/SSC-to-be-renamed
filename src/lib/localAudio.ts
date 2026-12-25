import type { preferences } from "./preferences.svelte";

// Only user-selected files are routed through Web Audio. The WebKit streaming
// element keeps its own native output and is never connected to this graph.
export class LocalAudio {
	#context = new AudioContext();
	#mix = this.#context.createGain();
	#eq = this.#context.createBiquadFilter();
	#compressor = this.#context.createDynamicsCompressor();
	#fade = this.#context.createGain();

	constructor(readonly audio: HTMLAudioElement) {
		const context = this.#context;
		context.createMediaElementSource(audio).connect(this.#mix);
		this.#mix.connect(this.#eq).connect(this.#compressor).connect(this.#fade).connect(context.destination);
		void context.resume();
	}

	update({ mono, equalizer, normalize }: Pick<typeof preferences.values, "mono" | "equalizer" | "normalize">) {
		this.#mix.channelCountMode = mono ? "explicit" : "max";
		this.#mix.channelCount = mono ? 1 : 2;
		this.#eq.type = equalizer === "Bass boost" ? "lowshelf" : equalizer === "Treble boost" ? "highshelf" : "peaking";
		this.#eq.frequency.value = equalizer === "Bass boost" ? 150 : equalizer === "Treble boost" ? 4000 : 1500;
		this.#eq.gain.value = equalizer === "Off" ? 0 : 4;
		this.#compressor.threshold.value = normalize ? -20 : 0;
		this.#compressor.ratio.value = normalize ? 4 : 1;
		this.#compressor.knee.value = normalize ? 12 : 0;
	}

	fadeOut(seconds: number) {
		const context = this.#context;
		const gain = this.#fade.gain;
		gain.cancelScheduledValues(context.currentTime);
		gain.setValueAtTime(1, context.currentTime);
		gain.linearRampToValueAtTime(0, context.currentTime + seconds);
	}

	fadeIn(seconds: number) {
		const gain = this.#fade.gain;
		gain.setValueAtTime(0, this.#context.currentTime);
		gain.linearRampToValueAtTime(1, this.#context.currentTime + seconds);
	}

	close() {
		this.audio.pause();
		this.audio.removeAttribute("src");
		this.audio.load();
		void this.#context.close();
	}
}
