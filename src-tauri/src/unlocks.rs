//! A local estimate for this installation, independent of Spotify's retry policy.
use crate::{error, state::AppState};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

const HOURS: u64 = 3;
const WINDOW_MS: u64 = HOURS * 60 * 60 * 1000;

#[derive(Serialize)]
pub struct Usage {
    count: usize,
    hours: u64,
    saved: bool,
}

#[tauri::command(async)]
pub fn unlock_usage(state: tauri::State<'_, AppState>) -> error::Result<Usage> {
    state.playback_limit.usage(SystemTime::now())
}

pub struct History {
    times: Vec<u64>,
    path: Option<PathBuf>,
    saved: bool,
}

impl History {
    pub fn load(cooldown: Option<&Path>, now: u64) -> Self {
        let path = cooldown.map(|file| file.with_file_name("playback-unlocks.json"));
        let saved = path
            .as_ref()
            .and_then(|file| fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice::<Vec<u64>>(&bytes).ok());
        let seed = saved.is_none();
        let times = saved.unwrap_or_else(|| {
            // Import only successful timestamps on upgrade. Never merge two
            // histories: two legitimate successes can share the same second.
            let log = path
                .as_ref()
                .and_then(|p| fs::read_to_string(p.with_file_name("playback-calls.log")).ok())
                .unwrap_or_default();
            log.lines()
                .filter_map(|line| {
                    let date = line.strip_suffix(" License 200")?;
                    let time = httpdate::parse_http_date(date).ok()?;
                    Some(crate::playback_limit::millis(time))
                })
                .collect()
        });
        let mut history = Self {
            times,
            saved: path.is_some(),
            path,
        };
        if history.prune(now) || (seed && !history.times.is_empty()) {
            history.save();
        }
        history
    }

    fn prune(&mut self, now: u64) -> bool {
        let before = self.times.len();
        self.times
            .retain(|&timestamp| timestamp <= now && now - timestamp < WINDOW_MS);
        before != self.times.len()
    }

    fn save(&mut self) {
        let Some(path) = &self.path else { return };
        let temp = path.with_extension("tmp");
        self.saved = serde_json::to_vec(&self.times).ok().is_some_and(|data| {
            fs::write(&temp, data)
                .and_then(|()| fs::rename(&temp, path))
                .is_ok()
        });
        if !self.saved {
            let _ = fs::remove_file(temp);
        }
    }

    pub fn record(&mut self, now: u64) {
        self.prune(now);
        self.times.push(now);
        self.save();
    }

    pub fn usage(&mut self, now: u64) -> Usage {
        if self.prune(now) {
            self.save();
        }
        Usage {
            count: self.times.len(),
            hours: HOURS,
            saved: self.saved,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback_limit::{PlaybackLimit, Stage::*, millis};
    use reqwest::StatusCode;
    use std::time::Duration;

    #[test]
    fn only_successful_unlocks_survive_restart_and_expire_individually() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        let limit = || PlaybackLimit::new(Some(dir.join("wait.json")));
        let first = limit();
        let now = SystemTime::now() - Duration::from_secs(90);
        let later = now + Duration::from_secs(60);
        for stage in [Media, Manifest, Certificate] {
            first.record(stage, StatusCode::OK, None, now).unwrap();
        }
        for status in [
            StatusCode::UNAUTHORIZED,
            StatusCode::FORBIDDEN,
            StatusCode::TOO_MANY_REQUESTS,
            StatusCode::BAD_GATEWAY,
        ] {
            let _ = first.record(License, status, None, now);
        }
        assert_eq!(first.usage(now).unwrap().count, 0);
        for time in [now, now, later] {
            first.record(License, StatusCode::OK, None, time).unwrap();
        }
        let file = dir.join("playback-unlocks.json");
        let stored: Vec<u64> = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(stored, vec![millis(now), millis(now), millis(later)]);
        fs::remove_file(dir.join("playback-calls.log")).unwrap();
        let reopened = limit();
        let end = now + Duration::from_millis(WINDOW_MS);
        assert_eq!(
            reopened
                .usage(end - Duration::from_millis(1))
                .unwrap()
                .count,
            3
        );
        assert_eq!(reopened.usage(end).unwrap().count, 1);
        assert_eq!(
            reopened.usage(end + Duration::from_secs(60)).unwrap().count,
            0
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), "[]");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn upgrade_seeds_from_recent_successes_once_even_with_a_damaged_history() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        let file = dir.join("wait.json");
        let now = SystemTime::now();
        let date = httpdate::fmt_http_date(now);
        let old = httpdate::fmt_http_date(now - Duration::from_secs(HOURS * 3600));
        fs::write(dir.join("playback-unlocks.json"), "[").unwrap();
        fs::write(dir.join("playback-calls.log"),
            format!("{old} License 200\n{date} License 200\n{date} License 429\n{date} Media 200\n{date} License sent: 200\n")).unwrap();
        for _ in 0..2 {
            let usage = PlaybackLimit::new(Some(file.clone())).usage(now).unwrap();
            assert!(usage.saved);
            assert_eq!(usage.count, 1);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unavailable_storage_keeps_a_session_count() {
        let mut history = History::load(None, 0);
        history.record(1);
        let usage = history.usage(2);
        assert!(!usage.saved);
        assert_eq!(usage.count, 1);
    }
}
