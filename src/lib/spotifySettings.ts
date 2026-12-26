import type { Choice, Preference } from "./preferences.svelte";

export type Setting = {
	label: string;
	detail?: string;
	preference?: Preference;
	choice?: Choice;
	action?: "spotify" | "private" | "proxy";
	value?: string;
};

export const spotifySettings: { title: string; settings: Setting[] }[] = [
	{
		title: "Language",
		settings: [{ label: "App language", detail: "SSC is currently available in English.", value: "English" }],
	},
	{
		title: "Explicit content",
		settings: [{ label: "Hide explicit search results", detail: "Leave out songs marked E when you search in SSC.", preference: "hideExplicitSearch" }],
	},
	{
		title: "Audio quality",
		settings: [
			{ label: "Streaming quality", choice: "quality", detail: "Applies to the next stream. Automatic and Normal prefer 128 kbps. Low and High select the lowest or highest available rate." },
			{ label: "Auto adjust quality", preference: "autoQuality", detail: "Prefer a lower quality for two minutes after playback stalls." },
			{ label: "Volume level", choice: "level", detail: "Adjust playback volume for your environment." },
		],
	},
	{
		title: "Your Library",
		settings: [
			{ label: "Use compact library layout", detail: "Show playlists as a simple list of names.", preference: "compactLibrary" },
			{ label: "Show local files", detail: "Choose audio files in Your Library. They stay on this device for this session.", preference: "showLocalFiles" },
		],
	},
	{
		title: "Display",
		settings: [
			{ label: "Show the now-playing panel when a song starts", preference: "openNowPlaying" },
			{ label: "Show Daily Mixes on Home", preference: "showMixes" },
			{ label: "Show media key overlay", detail: "Show a note in SSC when you use a media key.", preference: "mediaOverlay" },
			{ label: "Friend Activity and Canvas", detail: "These features are available in the Spotify app.", action: "spotify" },
		],
	},
	{
		title: "Social",
		settings: [
			{ label: "Read Spotify web-player activity", detail: "Let SSC read the current song from its Spotify sign-in window. This only affects SSC’s display; it does not change Spotify sharing or prevent Spotify playback 429s.", preference: "spotifyPlaybackCapture" },
			{ label: "Private session in SSC", detail: "Stop saving songs to local history until you sign out or quit. Spotify sharing settings stay unchanged.", action: "private" },
			{ label: "Spotify privacy and sharing", detail: "In Spotify’s Social settings, manage private sessions, listening activity, recently played artists and public playlists.", action: "spotify" },
		],
	},
	{
		title: "Playback",
		settings: [
			{ label: "Play the next song automatically", detail: "Continue through a playlist when a song ends.", preference: "autoAdvance" },
			{ label: "Autoplay", detail: "When your queue ends, continue with other Spotify songs by the same artist.", preference: "autoplay" },
			{ label: "Automix", detail: "Spotify manages transitions in supported playlists in its own app.", action: "spotify" },
		],
	},
	{
		title: "Local file playback",
		settings: [
			{ label: "Crossfade songs", detail: "Overlap the last three seconds of local songs when advancing automatically.", preference: "crossfade" },
			{ label: "Even out volume", detail: "Reduce the difference between loud and quiet passages.", preference: "normalize" },
			{ label: "Mono audio", detail: "Play the same sound in both ears.", preference: "mono" },
			{ label: "Equalizer", choice: "equalizer" },
		],
	},
	{
		title: "Startup and window behavior",
		settings: [
			{ label: "Open SSC after you log in to your computer", choice: "startup" },
			{ label: "Close button should minimize the window", preference: "minimizeOnClose" },
		],
	},
	{
		title: "Advanced",
		settings: [
			{ label: "Hardware acceleration", detail: "Managed by the system webview.", value: "System" },
			{ label: "Proxy type", detail: "Applies to SSC’s Spotify API requests. WebKit uses your system network settings.", action: "proxy" },
		],
	},
];
