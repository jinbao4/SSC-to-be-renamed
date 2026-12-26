const ANYTIME = [
	"How are you feeling today?",
	"Hey, what’s up!",
	"What are we playing?",
	"Good to see you",
	"What’s the mood?",
	"Ready for some music?",
	"Pick something good",
	"Welcome back",
	"Got a song stuck in your head?",
];

function byTime(hour: number) {
	if (hour < 5) return ["Still up?", "Late night listening"];
	if (hour < 12) return ["Good morning", "Morning! Sleep well?"];
	if (hour < 18) return ["Good afternoon", "How’s your day going?"];
	return ["Good evening", "How was your day?"];
}

const KEY = "ssc:greeting";

/** A greeting for Home. It's never the same twice in a row, even after a restart. */
export function nextGreeting(hour = new Date().getHours(), random = Math.random): string {
	let last: string | null = null;
	try {
		last = localStorage.getItem(KEY);
	} catch {}
	const choices = [...ANYTIME, ...byTime(hour)].filter((text) => text !== last);
	const greeting = choices[Math.floor(random() * choices.length)];
	try {
		localStorage.setItem(KEY, greeting);
	} catch {}
	return greeting;
}
