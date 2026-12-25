use std::time::Duration;

use serde::Deserialize;
use tauri::State;

use crate::{
    error::{Error, Result},
    models::Lyrics,
    state::AppState,
};

const API: &str = "https://lrclib.net/api";

/// One song on LRCLIB, a free, open lyrics library.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Entry {
    track_name: String,
    artist_name: String,
    /// Seconds.
    duration: f64,
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

impl Entry {
    fn synced(&self) -> bool {
        self.synced_lyrics
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty())
    }

    /// Some copies have notes such as "Chorus:" between the words.
    fn labelled(&self) -> bool {
        let text = self.synced_lyrics.as_ref().or(self.plain_lyrics.as_ref());
        text.is_some_and(|text| text.lines().any(|line| is_label(split_time(line).1)))
    }

    fn lyrics(self) -> Option<Lyrics> {
        let text = |value: Option<String>| {
            value
                .map(|text| without_labels(&text))
                .filter(|text| !text.trim().is_empty())
        };
        let (synced, plain) = (text(self.synced_lyrics), text(self.plain_lyrics));
        (synced.is_some() || plain.is_some()).then_some(Lyrics { synced, plain })
    }
}

/// Lyrics for one song. `None` when there are none.
#[tauri::command]
pub async fn get_lyrics(
    state: State<'_, AppState>,
    title: String,
    artist: String,
    album: String,
    duration_ms: u64,
) -> Result<Option<Lyrics>> {
    find(&state.http()?, &title, &artist, &album, duration_ms).await
}

/// Tries the exact song first. If that has no timed lyrics, or an untidy copy, looks for
/// the same recording listed under a slightly different title or artist.
async fn find(
    http: &reqwest::Client,
    title: &str,
    artist: &str,
    album: &str,
    duration_ms: u64,
) -> Result<Option<Lyrics>> {
    if title.trim().is_empty() || artist.trim().is_empty() {
        return Ok(None);
    }
    let seconds = (duration_ms as f64 / 1000.0).round();
    let length = seconds.to_string();
    let exact: Option<Entry> = request(
        http,
        "get",
        &[
            ("track_name", title),
            ("artist_name", artist),
            ("album_name", album),
            ("duration", &length),
        ],
    )
    .await?;
    if exact
        .as_ref()
        .is_some_and(|entry| entry.synced() && !entry.labelled())
    {
        return Ok(exact.and_then(Entry::lyrics));
    }

    let (title, artist) = (base_title(title), main_artist(artist));
    let found = request::<Vec<Entry>>(
        http,
        "search",
        &[("track_name", title), ("artist_name", artist)],
    )
    .await;
    let other = match found {
        Ok(found) => best(found.unwrap_or_default(), title, artist, seconds),
        // What we have is better than an error.
        Err(_) if exact.is_some() => None,
        Err(error) => return Err(error),
    };
    let entry = match (exact, other) {
        (Some(exact), Some(other)) if !other.synced() || (exact.synced() && other.labelled()) => {
            Some(exact)
        }
        (exact, other) => other.or(exact),
    };
    Ok(entry.and_then(Entry::lyrics))
}

/// `None` when LRCLIB doesn't have it.
async fn request<T: serde::de::DeserializeOwned>(
    http: &reqwest::Client,
    path: &str,
    query: &[(&str, &str)],
) -> Result<Option<T>> {
    let response = http
        .get(format!("{API}/{path}"))
        .query(query)
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(|_| Error::Network("Couldn’t reach the lyrics service.".into()))?;
    match response.status() {
        reqwest::StatusCode::NOT_FOUND => Ok(None),
        status if status.is_success() => Ok(Some(response.json().await?)),
        status => Err(Error::Network(format!(
            "The lyrics service returned {status}."
        ))),
    }
}

/// The same title and artist at nearly the same length, timed and tidy lyrics first. The length
/// matters: lyrics timed for another version would run out of step.
fn best(entries: Vec<Entry>, title: &str, artist: &str, seconds: f64) -> Option<Entry> {
    let (title, artist) = (plain_text(title), plain_text(artist));
    let off = |entry: &Entry| (entry.duration - seconds).abs();
    entries
        .into_iter()
        .filter(|entry| {
            off(entry) <= 3.0
                && plain_text(base_title(&entry.track_name)) == title
                && plain_text(&entry.artist_name).contains(&artist)
        })
        .min_by(|a, b| {
            b.synced()
                .cmp(&a.synced())
                .then(a.labelled().cmp(&b.labelled()))
                .then(off(a).total_cmp(&off(b)))
        })
}

/// "[01:02.03] words" -> ("[01:02.03] ", "words").
fn split_time(line: &str) -> (&str, &str) {
    let mut rest = line.trim_start();
    while rest.starts_with('[') && rest[1..].starts_with(|c: char| c.is_ascii_digit()) {
        let Some(end) = rest.find(']') else { break };
        rest = rest[end + 1..].trim_start();
    }
    line.split_at(line.len() - rest.len())
}

/// A note about the song's structure that nobody sings: "Chorus:", "(Repeats 8X)", "One:".
fn is_label(text: &str) -> bool {
    const SECTIONS: &[&str] = &[
        "verse",
        "chorus",
        "hook",
        "bridge",
        "intro",
        "outro",
        "refrain",
        "prechorus",
        "interlude",
        "breakdown",
        "repeat",
        "repeats",
        "repeated",
        "instrumental",
    ];
    const COUNTS: &[&str] = &[
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "pre",
        "post", "x", "times", "all",
    ];
    let text = text.trim().to_lowercase();
    if text.starts_with('[') && text.ends_with(']') {
        return true;
    }
    let colon = text.ends_with(':');
    let bracketed = text.starts_with('(') && text.ends_with(')');
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let number = |word: &str| word.len() <= 3 && word.starts_with(|c: char| c.is_ascii_digit());
    let section = words.iter().any(|word| SECTIONS.contains(word));
    let structural = words
        .iter()
        .all(|word| SECTIONS.contains(word) || COUNTS.contains(word) || number(word));
    // A lone word with a colon is a number or says who is singing: "One:", "Drake:".
    (colon && words.len() == 1)
        || (section && structural && (colon || bracketed || words.iter().any(|word| number(word))))
}

fn without_labels(text: &str) -> String {
    text.lines()
        .filter(|line| !is_label(split_time(line).1))
        .collect::<Vec<_>>()
        .join("\n")
}

/// "Song (feat. Someone) - 2011 Remaster" -> "Song".
fn base_title(title: &str) -> &str {
    let lower = title.to_ascii_lowercase();
    let end = [" (feat", " [feat", " (with ", " (ft", " feat. ", " - "]
        .iter()
        .filter_map(|mark| lower.find(mark))
        .min()
        .unwrap_or(title.len());
    match title[..end].trim() {
        "" => title.trim(),
        base => base,
    }
}

/// Spotify joins artists with ", "; LRCLIB often lists only the first.
fn main_artist(artist: &str) -> &str {
    artist.split(", ").next().unwrap_or(artist).trim()
}

/// Letters and digits only, so "Don't" matches "Don’t".
fn plain_text(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, artist: &str, duration: f64, synced: bool) -> Entry {
        Entry {
            track_name: title.into(),
            artist_name: artist.into(),
            duration,
            synced_lyrics: synced.then(|| "[00:01.00]line".into()),
            plain_lyrics: Some("line".into()),
        }
    }

    #[test]
    fn trims_titles_to_the_song_itself() {
        assert_eq!(base_title("Song (feat. Someone)"), "Song");
        assert_eq!(base_title("Song - 2011 Remaster"), "Song");
        assert_eq!(base_title("Song (With Someone) [Live]"), "Song");
        assert_eq!(base_title("Étude (Part 2)"), "Étude (Part 2)");
        assert_eq!(base_title(" - "), "-");
        assert_eq!(main_artist("One, Two"), "One");
    }

    #[test]
    fn picks_the_same_recording_and_prefers_timed_lyrics() {
        let found = best(
            vec![
                entry("Song", "Singer", 200.0, false),
                entry("Song (Live)", "Singer", 200.0, true),
                entry("Song", "Somebody Else", 200.0, true),
                entry("Song", "Singer", 240.0, true),
                entry("song (feat. Guest)", "SINGER & Guest", 202.0, true),
            ],
            "Song",
            "Singer",
            200.0,
        )
        .unwrap();
        assert_eq!(found.duration, 202.0);
        assert!(found.synced());
        assert!(
            best(
                vec![entry("Song", "Singer", 210.0, true)],
                "Song",
                "Singer",
                200.0
            )
            .is_none()
        );
    }

    #[test]
    fn hides_labels_but_keeps_sung_lines() {
        for label in [
            "One:",
            "Repeat Three:",
            "(Repeats 8X)",
            "[Chorus]",
            "[Verse 1: Someone]",
            "Chorus 2x",
            "Pre-Chorus:",
            "Someone:",
        ] {
            assert!(is_label(label), "{label}");
        }
        for sung in [
            "",
            "One",
            "One, two, three",
            "(oh yeah)",
            "She said to me:",
            "Repeat after me",
            "Bridge",
            "I'm off the hook",
            "24/7",
        ] {
            assert!(!is_label(sung), "{sung}");
        }
        assert_eq!(
            without_labels("[00:01.00] One:\n[00:02.00][00:09.00] words\n[00:03.00]"),
            "[00:02.00][00:09.00] words\n[00:03.00]"
        );
    }

    #[test]
    fn prefers_a_copy_without_labels() {
        let mut untidy = entry("Song", "Singer", 200.0, true);
        untidy.synced_lyrics = Some("[00:01.00]Chorus:\n[00:02.00]line".into());
        let tidy = entry("Song", "Singer", 201.0, true);
        let found = best(vec![untidy, tidy], "Song", "Singer", 200.0).unwrap();
        assert_eq!(found.duration, 201.0);
    }

    #[test]
    fn an_instrumental_has_no_lyrics() {
        let entry: Entry = serde_json::from_str(
            r#"{"trackName":"Song","instrumental":true,"syncedLyrics":null,"plainLyrics":""}"#,
        )
        .unwrap();
        assert!(entry.lyrics().is_none());
    }

    /// Uses the real service: `cargo test live_lyrics -- --ignored --nocapture`.
    /// Prints counts only, not the lyrics.
    #[test]
    #[ignore = "needs the internet"]
    fn live_lyrics() {
        let http = reqwest::Client::builder()
            .user_agent("ssc/test")
            .build()
            .unwrap();
        for (title, artist, album, ms, expected) in [
            (
                "Ocean Prime (feat. Boldy James)",
                "The Alchemist, Boldy James",
                "",
                99_800,
                true,
            ),
            (
                "Bohemian Rhapsody - Remastered 2011",
                "Queen",
                "A Night At The Opera (2011 Remaster)",
                354_320,
                true,
            ),
            ("EARFQUAKE", "Tyler, The Creator", "IGOR", 190_066, true),
            (
                "Blinding Lights",
                "The Weeknd",
                "After Hours",
                200_040,
                true,
            ),
            (
                "Déjà Vu (feat. JAY-Z)",
                "Beyoncé, JAY-Z",
                "B'Day",
                240_280,
                true,
            ),
            // Only the backup search can match this name.
            (
                "Blinding Lights - Some Other Edition",
                "The Weeknd, Nobody Zzqqx",
                "Zzqqx",
                200_040,
                true,
            ),
            // The exact entry is untidy and only partly timed; a cleaner one exists.
            (
                "Machine Gun Funk - 2005 Remaster",
                "The Notorious B.I.G.",
                "Ready to Die (The Remaster)",
                255_600,
                true,
            ),
            ("Not A Real Song Zzqqx", "Nobody Zzqqx", "", 100_000, false),
        ] {
            let started = std::time::Instant::now();
            let found =
                tauri::async_runtime::block_on(find(&http, title, artist, album, ms)).unwrap();
            let timed = found
                .as_ref()
                .and_then(|l| l.synced.as_ref())
                .map_or(0, |s| s.lines().count());
            println!("{title}: {timed} timed lines in {:?}", started.elapsed());
            assert_eq!(timed > 0, expected, "{title}");
            let text = found.and_then(|l| l.synced).unwrap_or_default();
            assert!(!text.lines().any(|line| is_label(split_time(line).1)));
        }
    }
}
