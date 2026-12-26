//! Development-only log of what happens in the Spotify window, so you can see
//! where playback stops. It goes to the terminal and to ssc-debug.log.
//!
//! It never records tokens, cookies, page text, song names or full addresses.
use std::{
    fs::File,
    io::Write,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use serde::Deserialize;
use tauri::{AppHandle, Manager, Url};

use crate::state::AppState;

static LOG: OnceLock<(Instant, Mutex<File>)> = OnceLock::new();
static WATCHING: AtomicBool = AtomicBool::new(false);

/// Counts what Spotify's own player tries to do. It changes nothing on the page.
pub const WATCH_SCRIPT: &str = r#"
(() => {
  if (location.hostname !== "open.spotify.com" || window.__sscDebug) return;
  const debug = (window.__sscDebug = {
    drm: null, keyRequests: [], playClicks: 0, plays: 0, started: 0, failures: [], media: new Set(),
    tokenRequests: 0, bearerRequests: 0,
  });
  const note = (list, value) => { if (!list.includes(value) && list.length < 10) list.push(value); };

  // Counts Spotify's token calls so you can see whether the capture script had
  // anything to catch. It reads no token, only the address, and changes nothing.
  const tokenUrl = (url) =>
    /\/(?:api\/token|get_access_token)|clienttoken/i.test(String(url || ""));
  const originalFetch = window.fetch;
  window.fetch = function (...args) {
    if (tokenUrl(typeof args[0] === "string" ? args[0] : args[0]?.url)) debug.tokenRequests++;
    return originalFetch.apply(this, args);
  };
  const originalXhrOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (method, url) {
    if (tokenUrl(url)) debug.tokenRequests++;
    return originalXhrOpen.apply(this, arguments);
  };

  const play = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function () {
    debug.plays++;
    debug.media.add(this);
    const result = play.apply(this, arguments);
    result?.then(() => debug.started++, (error) => note(debug.failures, error?.name || "unknown"));
    return result;
  };

  document.addEventListener("click", (event) => {
    const button = event.target?.closest?.("button");
    const name = `${button?.dataset.testid || ""} ${button?.getAttribute("aria-label") || ""}`;
    if (/play/i.test(name)) debug.playClicks++;
  }, true);

  const request = navigator.requestMediaKeySystemAccess?.bind(navigator);
  if (!request) { debug.drm = []; return; }
  navigator.requestMediaKeySystemAccess = (system, configs) => {
    const result = request(system, configs);
    result.then(() => note(debug.keyRequests, `${system} ok`),
      (error) => note(debug.keyRequests, `${system} ${error?.name || "failed"}`));
    return result;
  };
  const config = [{
    initDataTypes: ["cenc", "sinf", "skd"],
    audioCapabilities: [{ contentType: 'audio/mp4; codecs="mp4a.40.2"' }],
  }];
  Promise.all(["com.apple.fps", "com.widevine.alpha"].map((system) =>
    request(system, config).then(() => system, () => null)
  )).then((found) => { debug.drm = found.filter(Boolean); });
})();
"#;

/// Read from Rust every two seconds. The page can't call back into Marble with it.
const PROBE: &str = r#"
(() => {
  const debug = window.__sscDebug;
  const has = (id) => !!document.querySelector(`[data-testid="${id}"]`);
  const media = [...(debug?.media || [])];
  const ids = [...document.querySelectorAll("[data-testid]")].map((node) => node.dataset.testid);
  return {
    host: location.hostname,
    ready: document.readyState === "complete",
    width: innerWidth,
    safariAgent: /Version\/.*Safari\//.test(navigator.userAgent),
    watching: !!debug,
    captureInstalled: !!window.__sscCaptureInstalled,
    tokenRequests: debug?.tokenRequests ?? 0,
    bearerRequests: debug?.bearerRequests ?? 0,
    gotAccessToken: !!window.__sscLastIdentity,
    gotClientToken: !!window.__sscClientToken,
    tokenResponseKeys: window.__sscLastTokenResponseKeys ?? [],
    playbackTrackFound: !!window.__sscPlaybackTrackFound,
    accountMenu: has("user-widget-link"),
    playerBar: has("now-playing-widget") || has("control-button-playpause"),
    drm: debug?.drm ?? null,
    keyRequests: debug?.keyRequests ?? [],
    playClicks: debug?.playClicks ?? 0,
    plays: debug?.plays ?? 0,
    started: debug?.started ?? 0,
    failures: debug?.failures ?? [],
    mediaErrors: media.map((item) => item.error?.code).filter(Boolean),
    playing: media.some((item) => !item.paused && !item.ended && item.readyState > 2),
    parts: [...new Set(ids)].filter((id) => /^[a-z-]{1,40}$/.test(id)).sort().slice(0, 40),
  };
})()
"#;

#[derive(Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Page {
    host: String,
    ready: bool,
    width: u32,
    safari_agent: bool,
    watching: bool,
    /// Did your capture script install itself on this page?
    capture_installed: bool,
    /// How many Spotify token calls this page made while the script watched.
    token_requests: u32,
    /// How many signed-in Spotify API requests carried a bearer token.
    bearer_requests: u32,
    /// Did Marble accept and store the signed-in access token?
    got_access_token: bool,
    got_client_token: bool,
    token_response_keys: Vec<String>,
    playback_track_found: bool,
    account_menu: bool,
    player_bar: bool,
    /// `None` until the page has answered.
    drm: Option<Vec<String>>,
    key_requests: Vec<String>,
    play_clicks: u32,
    plays: u32,
    started: u32,
    failures: Vec<String>,
    media_errors: Vec<u8>,
    playing: bool,
    /// Named parts of Spotify's page, to tell the full site from a cut-down one.
    parts: Vec<String>,
}

/// A plain-language summary of the token capture, with no token in it.
fn token_status(page: &Page) -> String {
    if page.host != "open.spotify.com" {
        return "token capture: only runs on the player page".into();
    }
    if !page.capture_installed {
        return "token capture: YOUR CAPTURE SCRIPT DID NOT RUN on this page".into();
    }
    let token = if page.got_access_token {
        "access token saved in Marble"
    } else {
        "no access token saved yet"
    };
    let client = if page.got_client_token {
        "client token seen"
    } else {
        "no client token yet"
    };
    format!(
        "token capture: script ran, {} token request(s), {} authenticated bearer request(s), {token}, {client}",
        page.token_requests, page.bearer_requests
    )
}

/// The first step that isn't working.
fn diagnose(page: &Page, ssc_has_song: bool) -> &'static str {
    if page.host != "open.spotify.com" {
        "WAITING: not on Spotify's player page yet (still signing in?)"
    } else if !page.ready || !page.watching || page.drm.is_none() {
        "WAITING: Spotify's page is still loading"
    } else if page.playing && ssc_has_song {
        "OK: Spotify is playing and Marble shows the song"
    } else if page.playing {
        "STOPPED AT Marble: Spotify is playing, but Marble didn't get the song"
    } else if page.drm.as_ref().is_some_and(Vec::is_empty) {
        "STOPPED AT PROTECTED AUDIO: this window can't play Spotify's protected songs"
    } else if !page.failures.is_empty() || !page.media_errors.is_empty() {
        "STOPPED AT AUDIO: Spotify tried to play and got an error"
    } else if page.started > 0 {
        "PAUSED: a song started and isn't playing now"
    } else if page.plays > 0 {
        "WAITING: Spotify is trying to start a song"
    } else if page.play_clicks > 0 {
        "STOPPED AT SPOTIFY: play was clicked, but Spotify never tried to start audio"
    } else if !page.player_bar {
        "NO PLAYER BAR: Spotify's page has no player yet. Press play on a song"
    } else {
        "READY: press play on a song"
    }
}

pub fn init(app: &AppHandle) {
    if !cfg!(debug_assertions) {
        return;
    }
    let opened = app.path().app_log_dir().ok().and_then(|dir| {
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join("ssc-debug.log");
        Some((File::create(&path).ok()?, path))
    });
    if let Some((file, path)) = opened {
        let _ = LOG.set((Instant::now(), Mutex::new(file)));
        log(&format!("Marble started. Log: {}", path.display()));
    }
}

pub(crate) fn log(line: &str) {
    let Some((start, file)) = LOG.get() else {
        return;
    };
    let line = format!("[debug +{}s] {line}", start.elapsed().as_secs());
    eprintln!("{line}");
    if let Ok(mut file) = file.lock() {
        let _ = writeln!(file, "{line}");
    }
}

/// Logs the site only, because the rest of an address can be private.
pub fn page_loaded(url: &Url) {
    log(&format!("page loaded: {}", url.host_str().unwrap_or("?")));
}

/// Checks the window every two seconds and logs only what changed.
pub fn watch(app: AppHandle, label: &'static str) {
    if LOG.get().is_none() || WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    log("Spotify window opened");
    std::thread::spawn(move || {
        while let Some(window) = app.get_webview_window(label) {
            let (send, receive) = std::sync::mpsc::channel();
            let asked = window.eval_with_callback(PROBE, move |answer| {
                let _ = send.send(answer);
            });
            let answer = asked
                .ok()
                .and_then(|_| receive.recv_timeout(Duration::from_secs(5)).ok());
            let visible = window.is_visible().unwrap_or(false);
            let has_song = app
                .state::<AppState>()
                .now_playing()
                .is_ok_and(|song| song.is_some());
            report(answer.as_deref(), visible, has_song);
            std::thread::sleep(Duration::from_secs(2));
        }
        log("Spotify window closed");
        WATCHING.store(false, Ordering::SeqCst);
    });
}

fn report(answer: Option<&str>, visible: bool, has_song: bool) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let entry = match answer.map(serde_json::from_str::<Page>) {
        Some(Ok(page)) => format!(
            "{}\n    window visible: {visible}, Marble has song: {has_song}\n    {}\n    {page:?}",
            diagnose(&page, has_song),
            token_status(&page)
        ),
        Some(Err(error)) => format!("couldn't read the page status: {error}"),
        None => "the Spotify page didn't answer".into(),
    };
    if let Ok(mut last) = LAST.lock()
        && *last != entry
    {
        log(&entry);
        *last = entry;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(json: serde_json::Value) -> Page {
        let mut base = serde_json::json!({
            "host": "open.spotify.com", "ready": true, "watching": true,
            "playerBar": true, "drm": ["com.apple.fps"], "captureInstalled": true
        });
        base.as_object_mut()
            .unwrap()
            .extend(json.as_object().unwrap().clone());
        serde_json::from_value(base).unwrap()
    }

    #[test]
    fn names_the_step_that_failed() {
        let check = |json, song, expected: &str| {
            let found = diagnose(&page(json), song);
            assert!(found.starts_with(expected), "{found}");
        };
        use serde_json::json;
        check(json!({ "host": "accounts.spotify.com" }), false, "WAITING");
        check(json!({ "drm": null }), false, "WAITING");
        check(json!({}), false, "READY");
        check(json!({ "playerBar": false }), false, "NO PLAYER BAR");
        check(json!({ "drm": [] }), false, "STOPPED AT PROTECTED AUDIO");
        check(json!({ "playClicks": 1 }), false, "STOPPED AT SPOTIFY");
        check(
            json!({ "plays": 1, "failures": ["NotSupportedError"] }),
            false,
            "STOPPED AT AUDIO",
        );
        check(
            json!({ "started": 1, "playing": true }),
            false,
            "STOPPED AT Marble",
        );
        check(json!({ "started": 1, "playing": true }), true, "OK");
    }
}
