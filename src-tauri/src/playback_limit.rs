//! Keep playback requests quiet across track changes and app restarts.
//! A separate timestamp history counts successful unlocks for Settings.
use crate::error::{Error, Result};
use reqwest::{
    StatusCode,
    header::{HeaderMap, HeaderValue, RETRY_AFTER},
};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Debug, PartialEq, Eq)]
pub enum Stage {
    Media,
    Manifest,
    Certificate,
    License,
}

#[derive(Default, Serialize, Deserialize)]
struct Wait {
    until_ms: u64,
    failures: u8,
    #[serde(default)]
    estimated: bool,
}

pub struct PlaybackLimit {
    file: Option<PathBuf>,
    wait: Mutex<Wait>,
    unlocks: Mutex<crate::unlocks::History>,
}

pub(crate) fn millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn retry_delay(value: &str, now: SystemTime) -> Option<Duration> {
    let value = value.trim();
    let delay = match value.parse::<u64>() {
        Ok(seconds) => Duration::from_secs(seconds),
        Err(_) => httpdate::parse_http_date(value)
            .ok()?
            .duration_since(now)
            .ok()?,
    };
    (!delay.is_zero() && now.checked_add(delay).is_some()).then_some(delay)
}

// Launches and sign-ins, so the log shows what led up to a refusal.
#[derive(Clone, Copy)]
pub enum Event {
    Started,
    SignedIn,
    Restored,
    SessionOnly,
    SignedOut,
    Unauthorized,
    Expired(crate::auth::ExpirySource),
}

impl Event {
    fn label(self) -> &'static str {
        use crate::auth::ExpirySource;
        match self {
            Self::Started => "Marble started",
            Self::SignedIn => "Signed in",
            Self::Restored => "Session restored",
            Self::SessionOnly => "Session active (current run only)",
            Self::SignedOut => "Signed out",
            Self::Unauthorized => "Session ended (HTTP 401)",
            Self::Expired(ExpirySource::SessionOnly) => "Session ended (invalid session)",
            Self::Expired(ExpirySource::Reported) => "Session ended (reported expiry)",
            Self::Expired(ExpirySource::Estimated) => "Session ended (estimated expiry)",
            Self::Expired(ExpirySource::Unknown) => "Session ended (legacy expiry)",
        }
    }
}

// The last few hundred playback calls, to show what led up to a refusal. Each line
// is a time, a step and a status, or what Spotify said when it refused. Never add
// songs, accounts or tokens.
const KEEP_CALLS: usize = 400;

fn note_call(path: &std::path::Path, stage: &Stage, status: StatusCode, now: SystemTime) {
    note(path, &format!("{stage:?} {}", status.as_u16()), now);
}

fn note(path: &std::path::Path, entry: &str, now: SystemTime) {
    let old = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<_> = old.lines().collect();
    let mut text = lines[lines.len().saturating_sub(KEEP_CALLS - 1)..].join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    let time = httpdate::fmt_http_date(now);
    text.push_str(&format!("{time} {entry}\n"));
    if std::fs::write(path, text).is_err() {
        crate::debug::log("Could not record a playback call");
    }
}

/// Spotify's own words, without anything that could be an ID, email, link or token.
fn plain_words(text: &str) -> String {
    let joins = |c: char| c.is_alphanumeric() || "_-+/=.@:%~".contains(c);
    let mut out = String::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        if !joins(first) {
            let shown = first == ' ' || first.is_ascii_punctuation();
            out.push(if shown { first } else { ' ' });
            rest = &rest[first.len_utf8()..];
            continue;
        }
        let end = rest.find(|c| !joins(c)).unwrap_or(rest.len());
        let (word, after) = rest.split_at(end);
        let digits = word.chars().filter(char::is_ascii_digit).count();
        let letters = word.chars().any(char::is_alphabetic);
        let private = word.len() >= 20
            || digits >= 8
            || (digits > 0 && letters)
            || word.contains('@')
            || word.contains("//");
        out.push_str(if private { "[hidden]" } else { word });
        rest = after;
    }
    let words: Vec<_> = out.split_whitespace().collect();
    words.join(" ").chars().take(200).collect()
}

/// What Spotify sent with a refusal: any wait, any allowance and its message.
fn refusal(headers: &HeaderMap, body: &[u8]) -> String {
    let value = |v: &HeaderValue| plain_words(&String::from_utf8_lossy(v.as_bytes()));
    let mut parts = vec![match headers.get(RETRY_AFTER) {
        Some(wait) => format!("wait {}", value(wait)),
        None => "no wait given".into(),
    }];
    for (name, v) in headers {
        if name.as_str().contains("ratelimit") || name.as_str().contains("rate-limit") {
            parts.push(format!("{name} {}", value(v)));
        }
    }
    let message = plain_words(&String::from_utf8_lossy(body));
    parts.push(if message.is_empty() {
        "no message".into()
    } else {
        format!("message {message}")
    });
    parts.join("; ")
}

impl Wait {
    fn check(&self, now: SystemTime) -> Result<()> {
        let remaining = self.until_ms.saturating_sub(millis(now));
        if remaining == 0 {
            Ok(())
        } else {
            Err(Error::PlaybackLimited {
                seconds: remaining.div_ceil(1000),
                estimated: self.estimated,
            })
        }
    }
}

impl PlaybackLimit {
    pub fn new(file: Option<PathBuf>) -> Self {
        let wait = file
            .as_ref()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default();
        let unlocks = crate::unlocks::History::load(file.as_deref(), millis(SystemTime::now()));
        Self {
            file,
            unlocks: Mutex::new(unlocks),
            wait: Mutex::new(wait),
        }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Wait>> {
        self.wait
            .lock()
            .map_err(|_| Error::Other("playback state is unavailable".into()))
    }

    pub fn event(&self, event: Event) {
        if let Some(path) = &self.file
            && let Ok(_guard) = self.lock()
        {
            note(
                &path.with_file_name("playback-calls.log"),
                event.label(),
                SystemTime::now(),
            );
        }
    }

    /// Notes the size of an unlock request and how it was sent, never what was in it.
    pub fn unlock_sent(&self, bytes: usize, response: &reqwest::Response) {
        if let Some(file) = &self.file
            && let Ok(_one_at_a_time) = self.lock()
        {
            note(
                &file.with_file_name("playback-calls.log"),
                &format!("License sent: {bytes} bytes over {:?}", response.version()),
                SystemTime::now(),
            );
        }
    }

    /// Only a wait that Spotify gave is enforced. Marble's own is advice for the listener.
    pub fn check(&self) -> Result<()> {
        let wait = self.lock()?;
        if wait.estimated {
            return Ok(());
        }
        wait.check(SystemTime::now())
    }

    /// Hands the response back unless Spotify refused it.
    pub async fn observe(
        &self,
        stage: Stage,
        mut response: reqwest::Response,
    ) -> Result<reqwest::Response> {
        let retry = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|v| v.to_str().ok());
        let entry = format!("{stage:?} refused:");
        // Start the wait first, so nothing else is asked for while the message arrives.
        let result = self.record(stage, response.status(), retry, SystemTime::now());
        if response.status() == StatusCode::TOO_MANY_REQUESTS
            && let Some(file) = &self.file
        {
            let mut body = Vec::new();
            while body.len() < 2048
                && let Ok(Some(part)) = response.chunk().await
            {
                body.extend_from_slice(&part);
            }
            body.truncate(2048);
            let said = refusal(response.headers(), &body);
            let _one_at_a_time = self.lock()?;
            note(
                &file.with_file_name("playback-calls.log"),
                &format!("{entry} {said}"),
                SystemTime::now(),
            );
            // Names only, in case Spotify gives a wait under a name Marble doesn't know.
            let names: Vec<_> = response
                .headers()
                .keys()
                .map(|name| name.as_str())
                .collect();
            if !names.is_empty() {
                note(
                    &file.with_file_name("playback-calls.log"),
                    &format!("{entry} headers {}", names.join(", ")),
                    SystemTime::now(),
                );
            }
        }
        result.map(|()| response)
    }

    pub(crate) fn usage(&self, now: SystemTime) -> Result<crate::unlocks::Usage> {
        self.unlocks
            .lock()
            .map(|mut history| history.usage(millis(now)))
            .map_err(|_| Error::Other("Unlock history is unavailable.".into()))
    }

    pub(crate) fn record(
        &self,
        stage: Stage,
        status: StatusCode,
        retry: Option<&str>,
        now: SystemTime,
    ) -> Result<()> {
        crate::debug::log(&format!(
            "Playback {stage:?} HTTP status {}",
            status.as_u16()
        ));
        if let Some(file) = &self.file {
            let _one_at_a_time = self.lock()?;
            note_call(
                &file.with_file_name("playback-calls.log"),
                &stage,
                status,
                now,
            );
        }
        if status != StatusCode::TOO_MANY_REQUESTS {
            // Media lookups can still succeed while licenses are limited.
            if stage == Stage::License && status.is_success() {
                // A counter failure must never break playback.
                if let Ok(mut history) = self.unlocks.lock() {
                    history.record(millis(now));
                }
                let mut wait = self.lock()?;
                if wait.failures > 0 && (wait.estimated || wait.check(now).is_ok()) {
                    *wait = Wait::default();
                    if let Some(path) = &self.file {
                        let _ = std::fs::remove_file(path);
                    }
                }
            }
            return Ok(());
        }

        let mut wait = self.lock()?;
        let now_ms = millis(now);
        if now_ms.saturating_sub(wait.until_ms) > 30 * 60 * 1000 {
            wait.failures = 0;
        }
        // Concurrent responses count as one attempt. Never shorten a wait.
        if now_ms >= wait.until_ms {
            wait.failures = wait.failures.saturating_add(1);
        }
        let supplied = retry.and_then(|value| retry_delay(value, now));
        // A late, undated refusal must not turn a server deadline into advice.
        if supplied.is_none() && !wait.estimated && now_ms < wait.until_ms {
            return wait.check(now);
        }
        // Spotify doesn't usually say how long to wait. Suggest 30 seconds, then twice as
        // long each time that turns out to be too short, up to 8 minutes.
        let fallback = 30 << (wait.failures.clamp(1, 5) - 1);
        let delay = supplied.unwrap_or(Duration::from_secs(fallback));
        let until_ms = millis(now + delay);
        // Spotify's own wait always replaces one that Marble suggested.
        if until_ms > wait.until_ms || (supplied.is_some() && wait.estimated) {
            wait.until_ms = until_ms;
            wait.estimated = supplied.is_none();
        }
        let source = if supplied.is_some() {
            "Retry-After"
        } else {
            "local backoff"
        };
        crate::debug::log(&format!(
            "Playback limited (429), attempt {}, waiting {}s ({source})",
            wait.failures,
            wait.until_ms.saturating_sub(now_ms).div_ceil(1000)
        ));
        if let Some(path) = &self.file {
            if let Ok(data) = serde_json::to_vec(&*wait) {
                if std::fs::write(path, data).is_err() {
                    crate::debug::log("Could not save playback cooldown for restart");
                }
            }
        }
        wait.check(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Stage::*;
    use tauri::async_runtime::block_on;

    fn limited(limit: &PlaybackLimit, stage: Stage, now: SystemTime, retry: Option<&str>) -> u64 {
        match limit.record(stage, StatusCode::TOO_MANY_REQUESTS, retry, now) {
            Err(Error::PlaybackLimited { seconds, estimated }) => {
                assert_eq!(estimated, limit.lock().unwrap().estimated);
                seconds
            }
            other => panic!("expected a cooldown, got {other:?}"),
        }
    }

    #[test]
    fn honors_retry_after_seconds_and_dates_without_shortening_active_waits() {
        let limit = PlaybackLimit::new(None);
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let date = httpdate::fmt_http_date(now + Duration::from_secs(83));
        assert_eq!(limited(&limit, Media, now, Some(&date)), 83);
        assert_eq!(limited(&limit, Manifest, now, Some("120")), 120);
        assert_eq!(limited(&limit, Certificate, now, Some("5")), 120);
        let wait = limit.lock().unwrap();
        assert_eq!(wait.failures, 1);
        assert!(matches!(
            wait.check(now + Duration::from_millis(119_500)),
            Err(Error::PlaybackLimited {
                seconds: 1,
                estimated: false
            })
        ));
        assert!(wait.check(now + Duration::from_secs(120)).is_ok());
    }

    #[test]
    fn consecutive_refusals_back_off_until_a_license_succeeds() {
        let limit = PlaybackLimit::new(None);
        let mut now = SystemTime::now();
        for seconds in [30, 60, 120, 240, 480, 480] {
            assert_eq!(limited(&limit, License, now, None), seconds);
            assert!(limit.lock().unwrap().estimated);
            now += Duration::from_secs(seconds + 1);
            limit.record(Media, StatusCode::OK, None, now).unwrap();
        }
        limit.record(License, StatusCode::OK, None, now).unwrap();
        assert_eq!(limited(&limit, License, now, Some("invalid")), 30);
        assert_eq!(
            limited(&limit, License, now + Duration::from_secs(1900), Some("0")),
            30
        );
    }

    #[test]
    fn records_only_the_latest_calls() {
        let path = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let now = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        for _ in 0..KEEP_CALLS + 5 {
            note_call(&path, &Media, StatusCode::OK, now);
        }
        note_call(&path, &License, StatusCode::TOO_MANY_REQUESTS, now);
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), KEEP_CALLS);
        assert_eq!(
            text.lines().last(),
            Some("Tue, 14 Nov 2023 22:13:20 GMT License 429")
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn lifecycle_markers_are_fixed_and_distinguish_restore_from_login() {
        use crate::auth::ExpirySource;
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&dir).unwrap();
        let limit = PlaybackLimit::new(Some(dir.join("wait.json")));
        for event in [
            Event::Started,
            Event::SignedIn,
            Event::Restored,
            Event::SessionOnly,
            Event::Unauthorized,
            Event::Expired(ExpirySource::Reported),
            Event::Expired(ExpirySource::Estimated),
            Event::Expired(ExpirySource::Unknown),
            Event::SignedOut,
        ] {
            limit.event(event);
        }
        let text = std::fs::read_to_string(dir.join("playback-calls.log")).unwrap();
        let entries: Vec<_> = text
            .lines()
            .map(|s| s.split_once(" GMT ").unwrap().1)
            .collect();
        assert_eq!(
            entries,
            [
                "Marble started",
                "Signed in",
                "Session restored",
                "Session active (current run only)",
                "Session ended (HTTP 401)",
                "Session ended (reported expiry)",
                "Session ended (estimated expiry)",
                "Session ended (legacy expiry)",
                "Signed out"
            ]
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn spotifys_own_wait_replaces_a_suggested_one() {
        let limit = PlaybackLimit::new(None);
        let now = SystemTime::now();
        assert_eq!(limited(&limit, License, now, None), 30);
        assert!(limit.check().is_ok());
        assert_eq!(limited(&limit, License, now, Some("12")), 12);
        assert_eq!(limited(&limit, License, now, None), 12);
        assert!(limit.check().is_err());
    }

    #[test]
    fn a_refusal_keeps_the_message_but_nothing_private() {
        let mut headers = HeaderMap::new();
        let body = br#"{"error":{"status":429,"message":"API rate limit exceeded"}}"#;
        assert_eq!(
            refusal(&headers, body),
            r#"no wait given; message {"error":{"status":429,"message":"API rate limit exceeded"}}"#
        );
        assert_eq!(refusal(&headers, b""), "no wait given; no message");
        headers.insert(RETRY_AFTER, HeaderValue::from_static("37"));
        headers.insert("x-ratelimit-remaining", HeaderValue::from_static("0"));
        headers.insert("set-cookie", HeaderValue::from_static("secret=value"));
        assert_eq!(
            refusal(&headers, b"slow down"),
            "wait 37; x-ratelimit-remaining 0; message slow down"
        );
        for private in [
            "someone@example.com",
            "4uLU6hMCjMI75M1A2tKUQC",
            "spotify:track:4uLU6hMCjMI75M1A2tKUQC",
            "https://example.com/a",
            "listener42",
            "1234567890",
            "abcdefghijklmnopqrstuvwxyz",
        ] {
            assert_eq!(
                plain_words(&format!("for {private}, no")),
                "for [hidden], no"
            );
        }
        assert_eq!(plain_words("a\u{0}\n\u{fffd}b"), "a b");
        assert!(plain_words(&"no ".repeat(500)).len() <= 200);
    }

    #[test]
    fn a_refused_response_is_recorded_and_others_are_handed_back() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&dir).unwrap();
        let limit = PlaybackLimit::new(Some(dir.join("wait.json")));
        let answer = |status: u16, body: &'static str| {
            let mut response = tauri::http::Response::new(body);
            *response.status_mut() = StatusCode::from_u16(status).unwrap();
            reqwest::Response::from(response)
        };
        let fine = block_on(limit.observe(Media, answer(200, "song"))).unwrap();
        assert_eq!(block_on(fine.text()).unwrap(), "song");
        let mut refusal = answer(429, "slow down");
        refusal
            .headers_mut()
            .insert("x-wait", HeaderValue::from_static("secret"));
        limit.unlock_sent(12, &refusal);
        let refused = block_on(limit.observe(License, refusal));
        assert!(matches!(refused, Err(Error::PlaybackLimited { .. })));
        // Marble chose this wait, so the listener can still try.
        assert!(limit.check().is_ok());
        let text = std::fs::read_to_string(dir.join("playback-calls.log")).unwrap();
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 5);
        assert!(lines[1].ends_with("License sent: 12 bytes over HTTP/1.1"));
        assert!(lines[2].ends_with("License 429"));
        assert!(lines[3].ends_with("License refused: no wait given; message slow down"));
        assert!(lines[4].ends_with("License refused: headers x-wait"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restart_keeps_wait_and_streak() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("wait.json");
        let open = || PlaybackLimit::new(Some(path.clone()));
        let now = SystemTime::now();
        assert_eq!(limited(&open(), License, now, None), 30);
        assert!(open().check().is_ok());
        assert_eq!(
            limited(&open(), License, now + Duration::from_secs(31), None),
            60
        );
        open()
            .record(License, StatusCode::OK, None, now + Duration::from_secs(40))
            .unwrap();
        assert!(!path.exists());
        assert!(dir.join("playback-calls.log").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
