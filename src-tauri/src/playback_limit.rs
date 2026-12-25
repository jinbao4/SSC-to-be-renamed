//! Keep playback requests quiet across track changes and app restarts.
//! Only the retry timestamp and number of consecutive refusals are persisted.
use crate::error::{Error, Result};
use reqwest::{StatusCode, header::RETRY_AFTER};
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
}

fn millis(time: SystemTime) -> u64 {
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

// The last few hundred playback calls, to show what led up to a refusal. Each line
// is a time, a step and a status. Never add songs, accounts or tokens.
const KEEP_CALLS: usize = 400;

fn note_call(path: &std::path::Path, stage: &Stage, status: StatusCode, now: SystemTime) {
    let old = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<_> = old.lines().collect();
    let mut text = lines[lines.len().saturating_sub(KEEP_CALLS - 1)..].join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    let time = httpdate::fmt_http_date(now);
    text.push_str(&format!("{time} {stage:?} {}\n", status.as_u16()));
    if std::fs::write(path, text).is_err() {
        crate::debug::log("Could not record a playback call");
    }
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
        Self {
            file,
            wait: Mutex::new(wait),
        }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Wait>> {
        self.wait
            .lock()
            .map_err(|_| Error::Other("playback state is unavailable".into()))
    }

    pub fn check(&self) -> Result<()> {
        self.lock()?.check(SystemTime::now())
    }

    pub fn observe(&self, stage: Stage, response: &reqwest::Response) -> Result<()> {
        let retry = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|v| v.to_str().ok());
        self.record(stage, response.status(), retry, SystemTime::now())
    }

    fn record(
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
                let mut wait = self.lock()?;
                if wait.failures > 0 && wait.check(now).is_ok() {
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
        // The license limit seems to cover about the last half hour, and Spotify doesn't
        // send a wait. Trying sooner is refused again, so start long.
        let fallback = if wait.failures <= 1 { 900 } else { 1800 };
        let delay = supplied.unwrap_or(Duration::from_secs(fallback));
        let until_ms = millis(now + delay);
        if until_ms > wait.until_ms {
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
            (wait.until_ms - now_ms).div_ceil(1000)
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
        for seconds in [900, 1800, 1800] {
            assert_eq!(limited(&limit, License, now, None), seconds);
            assert!(limit.lock().unwrap().estimated);
            now += Duration::from_secs(seconds + 1);
            limit.record(Media, StatusCode::OK, None, now).unwrap();
        }
        limit.record(License, StatusCode::OK, None, now).unwrap();
        assert_eq!(limited(&limit, License, now, Some("invalid")), 900);
        assert_eq!(
            limited(&limit, License, now + Duration::from_secs(2800), Some("0")),
            900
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
    fn restart_keeps_wait_and_streak() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("wait.json");
        let open = || PlaybackLimit::new(Some(path.clone()));
        let now = SystemTime::now();
        assert_eq!(limited(&open(), License, now, None), 900);
        assert!(matches!(
            open().check(),
            Err(Error::PlaybackLimited {
                estimated: true,
                ..
            })
        ));
        assert_eq!(
            limited(&open(), License, now + Duration::from_secs(1000), None),
            1800
        );
        open()
            .record(
                License,
                StatusCode::OK,
                None,
                now + Duration::from_secs(2801),
            )
            .unwrap();
        assert!(!path.exists());
        assert!(dir.join("playback-calls.log").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
