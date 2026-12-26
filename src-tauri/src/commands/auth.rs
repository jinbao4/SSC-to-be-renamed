use std::sync::atomic::Ordering;

use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, webview::PageLoadEvent};

use crate::{
    auth::{CAPTURE_SCRIPT, Identity},
    debug,
    error::{Error, Result},
    models::NowPlaying,
    playback_limit::Event,
    session::SystemVault,
    state::AppState,
};

const AUTH_WINDOW: &str = "spotify-auth";
// Desktop Safari, so open.spotify.com serves its full player instead of the
// phone layout (which has no player bar).
const DESKTOP_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.6 Safari/605.1.15";
const LOGIN_URL: &str =
    "https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F";

// WKWebView can still have layer commits in flight when authentication finishes.
// Hide immediately, then let WebKit unload the live page before closing its window.
fn dismiss_auth(window: &tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    {
        let _ = window.hide();
        let blank = tauri::Url::parse("about:blank").expect("static URL");
        if window.navigate(blank).is_ok() {
            return;
        }
        debug::log("Could not unload Spotify sign-in page");
    }
    if window.close().is_err() {
        debug::log("Could not close Spotify sign-in window");
    }
}

fn auth_page_loaded(window: tauri::WebviewWindow, page: tauri::webview::PageLoadPayload<'_>) {
    if !matches!(page.event(), PageLoadEvent::Finished) {
        return;
    }
    if page.url().as_str() == "about:blank" {
        debug::log("Spotify sign-in page unloaded");
        // Tauri queues close on the event loop, outside the navigation callback.
        let _ = window.close();
    } else {
        // Each new page starts with reading on, so pass the setting along again.
        let state = window.state::<AppState>();
        read_playback(
            &window,
            state.spotify_playback_capture.load(Ordering::SeqCst),
        );
        debug::page_loaded(page.url());
    }
}

/// Tells the sign-in page whether to read its player. SSC also ignores updates while this is off.
fn read_playback(window: &tauri::WebviewWindow, enabled: bool) {
    if window
        .eval(format!("window.__sscReadPlayback = {enabled};"))
        .is_err()
    {
        debug::log("Could not update the Spotify sign-in page");
    }
}

#[tauri::command]
pub fn sign_in(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    if let Some(window) = app.get_webview_window(AUTH_WINDOW) {
        window
            .show()
            .and_then(|_| window.set_focus())
            .map_err(|error| Error::Other(error.to_string()))?;
        window
            .navigate(
                LOGIN_URL
                    .parse::<tauri::Url>()
                    .map_err(|error| Error::Other(error.to_string()))?,
            )
            .map_err(|error| Error::Other(error.to_string()))?;
        return Ok(());
    }

    let url = LOGIN_URL
        .parse::<tauri::Url>()
        .map_err(|error| Error::Other(error.to_string()))?;
    let mut builder = WebviewWindowBuilder::new(&app, AUTH_WINDOW, WebviewUrl::External(url))
        .title("Spotify sign in")
        .inner_size(1024.0, 720.0)
        .user_agent(DESKTOP_USER_AGENT)
        .initialization_script(CAPTURE_SCRIPT)
        .on_page_load(auth_page_loaded);
    if cfg!(debug_assertions) {
        builder = builder.initialization_script(debug::WATCH_SCRIPT);
    }
    let window = builder
        .build()
        .map_err(|error| Error::Other(error.to_string()))?;
    debug::watch(app.clone(), AUTH_WINDOW);
    *state
        .web_player
        .lock()
        .map_err(|_| Error::Other("Spotify player state is unavailable".into()))? = Some(window);
    Ok(())
}

#[tauri::command(async)]
pub fn sign_out(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    {
        let mut session = state.session()?;
        session.sign_out(&SystemVault)?;
        state.playback_limit.event(Event::SignedOut);
        state
            .web_player
            .lock()
            .map_err(|_| Error::Other("Spotify player state is unavailable".into()))?
            .take();
    }
    *state
        .now_playing
        .lock()
        .map_err(|_| Error::Other("playback state is unavailable".into()))? = None;
    if let Some(window) = app.get_webview_window(AUTH_WINDOW) {
        dismiss_auth(&window);
    }
    if let Some(window) = app.get_webview_window("spotify-account") {
        let _ = window.close();
    }

    // Sign out the embedded browser too, even when the login window has already closed.
    // This separate window has no SSC commands or initialization scripts.
    let url = tauri::Url::parse("https://accounts.spotify.com/logout").expect("fixed Spotify URL");
    let logout = WebviewWindowBuilder::new(&app, "spotify-logout", WebviewUrl::External(url))
        .title("Signing out of Spotify")
        .inner_size(560.0, 520.0)
        .focused(false)
        .on_page_load(|window, page| {
            if matches!(page.event(), PageLoadEvent::Finished) {
                let _ = window.close();
            }
        })
        .build();
    if logout.is_err() {
        debug::log("Could not open Spotify logout page. Local session cleared.");
    }
    Ok(())
}

#[tauri::command]
pub fn spotify_identity(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    access_token: String,
    client_token: String,
    expires_at_ms: Option<u64>,
    anonymous: bool,
) -> Result<()> {
    ensure_spotify_auth_origin(&window)?;
    if access_token.is_empty() || access_token.len() > 8192 || client_token.len() > 8192 {
        return Err(Error::InvalidInput("invalid Spotify identity"));
    }

    let expiry_source = if expires_at_ms.is_some() {
        crate::auth::ExpirySource::Reported
    } else {
        crate::auth::ExpirySource::SessionOnly
    };
    let identity = Identity {
        access_token,
        client_token,
        expires_at_ms,
        expiry_source,
        anonymous,
    };
    if !identity.usable() {
        return Ok(());
    }
    let mut current = state.session()?;
    let mut web_player = state
        .web_player
        .lock()
        .map_err(|_| Error::Other("Spotify player state is unavailable".into()))?;
    // Ignore partial, repeated or late notifications from a closing sign-in window.
    if web_player.is_none() || !current.signed_in(identity) {
        return Ok(());
    }
    web_player.take();
    state.playback_limit.event(Event::SignedIn);
    if expiry_source == crate::auth::ExpirySource::SessionOnly {
        state.playback_limit.event(Event::SessionOnly);
    }
    *state
        .now_playing
        .lock()
        .map_err(|_| Error::Other("playback state is unavailable".into()))? = None;
    drop(web_player);
    drop(current);

    dismiss_auth(&window);
    Ok(())
}

#[tauri::command]
pub fn spotify_playback_update(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    state_update: Option<NowPlaying>,
) -> Result<()> {
    ensure_spotify_auth_origin(&window)?;
    // A final callback during unload must not overwrite SSC's player state.
    let web_player = state
        .web_player
        .lock()
        .map_err(|_| Error::Other("Spotify player state is unavailable".into()))?;
    if web_player.is_none() {
        return Ok(());
    }
    let mut now_playing = state
        .now_playing
        .lock()
        .map_err(|_| Error::Other("playback state is unavailable".into()))?;
    if !state.spotify_playback_capture.load(Ordering::SeqCst) {
        *now_playing = None;
        return Ok(());
    }
    if let Some(update) = &state_update {
        if !update.track.uri.starts_with("spotify:track:")
            || update.track.uri.len() > 256
            || update.track.title.len() > 512
            || update.track.artist.len() > 1024
            || update.track.album.len() > 512
            || update.track.duration_ms > 24 * 60 * 60 * 1000
        {
            return Err(Error::InvalidInput("invalid Spotify playback state"));
        }
    }
    *now_playing = state_update;
    Ok(())
}

#[tauri::command]
pub fn set_spotify_playback_capture(
    window: tauri::WebviewWindow,
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<()> {
    if window.label() != "main" {
        return Err(Error::InvalidInput(
            "playback capture settings must come from SSC",
        ));
    }
    state
        .spotify_playback_capture
        .store(enabled, Ordering::SeqCst);
    if let Some(page) = app.get_webview_window(AUTH_WINDOW) {
        read_playback(&page, enabled);
    }
    if !enabled {
        *state
            .now_playing
            .lock()
            .map_err(|_| Error::Other("playback state is unavailable".into()))? = None;
    }
    Ok(())
}

#[tauri::command]
pub fn now_playing(state: State<'_, AppState>) -> Result<Option<NowPlaying>> {
    state.now_playing()
}

/// Whether SSC currently holds a usable Spotify identity. Returns a plain
/// boolean only -- no token or account detail ever crosses to the frontend.
#[tauri::command(async)]
pub fn auth_status(app: AppHandle, state: State<'_, AppState>) -> Result<bool> {
    let (reconnect, signed_in) = {
        let mut session = state.session()?;
        let was_empty = session.current.is_none();
        let now = crate::auth::now_ms();
        let reopened = session.restore(&SystemVault)?;
        if let Some(source) = session.check_expiry(&SystemVault, now)? {
            state.playback_limit.event(Event::Expired(source));
        } else if was_empty && session.current.is_some() {
            state.playback_limit.event(Event::Restored);
            if session
                .current
                .as_ref()
                .is_some_and(|id| id.expiry_source == crate::auth::ExpirySource::SessionOnly)
            {
                state.playback_limit.event(Event::SessionOnly);
            }
        }
        let reconnect = session.reconnect(now) || reopened;
        (reconnect, session.current.is_some())
    };
    if reconnect && !crate::login_start() && app.get_webview_window(AUTH_WINDOW).is_none() {
        // Ask Spotify to continue its own browser session. If it needs user input,
        // the ordinary sign-in window stays open. Cancelling never triggers a loop.
        sign_in(app, state)?;
        return Ok(false);
    }
    Ok(signed_in)
}

fn ensure_spotify_auth_origin(window: &tauri::WebviewWindow) -> Result<()> {
    let url = window
        .url()
        .map_err(|error| Error::Other(error.to_string()))?;
    if window.label() != AUTH_WINDOW
        || url.origin().ascii_serialization() != "https://open.spotify.com"
    {
        return Err(Error::InvalidInput(
            "Spotify identity source is not trusted",
        ));
    }
    Ok(())
}

#[derive(serde::Serialize)]
pub struct Profile {
    name: String,
    image: Option<String>,
    account: Option<String>,
}

fn parse_profile(body: &serde_json::Value) -> Result<Profile> {
    let profile = &body["data"]["me"]["profile"];
    let name = ["name", "username"]
        .into_iter()
        .filter_map(|key| profile[key].as_str())
        .map(str::trim)
        .find(|text| !text.is_empty())
        .ok_or_else(|| Error::Other("Spotify profile unavailable.".into()))?;
    let image = profile["avatar"]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|source| {
            Some((
                source["width"].as_u64().unwrap_or(0),
                source["url"].as_str()?,
            ))
        })
        .filter(|(_, url)| url.starts_with("https://"))
        .max_by_key(|(width, _)| *width)
        .map(|(_, url)| url.to_owned());
    // Display names can be changed or shared. Only a stable profile ID
    // may select a saved queue, never the display name or a session token.
    let account = profile["username"]
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .or_else(|| profile["uri"].as_str()?.strip_prefix("spotify:user:"))
        .filter(|id| !id.is_empty() && id.len() <= 256)
        .map(str::to_owned);
    Ok(Profile {
        name: name.to_owned(),
        image,
        account,
    })
}

#[tauri::command]
pub async fn spotify_profile(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Profile> {
    let identity = state.identity()?;
    let result = state
        .pathfinder_as(
            &identity,
            "profileAttributes",
            "08ffb4730af3746e04a8301396f20875dbbce10c75243803091a9274eacc8ac0",
            serde_json::json!({}),
        )
        .await?;
    let profile = parse_profile(&result)?;
    if state.session()?.confirm(&SystemVault, &identity).is_err() {
        debug::log("Keychain unavailable. Session will last until quit.");
        use tauri::Emitter;
        let _ = window.emit("session-save-failed", ());
    }
    debug::log(if profile.image.is_some() {
        "Profile loaded with avatar"
    } else {
        "Profile loaded without avatar"
    });
    Ok(profile)
}

// Spotify manages account changes in its own window, without SSC's sign-in scripts or commands.
#[tauri::command]
pub async fn open_spotify_account(app: AppHandle) -> Result<()> {
    if let Some(window) = app.get_webview_window("spotify-account") {
        return window
            .unminimize()
            .and_then(|_| window.show())
            .and_then(|_| window.set_focus())
            .map_err(|e| Error::Other(e.to_string()));
    }
    let url =
        tauri::Url::parse("https://www.spotify.com/account/").expect("fixed Spotify account URL");
    WebviewWindowBuilder::new(&app, "spotify-account", WebviewUrl::External(url))
        .title("Spotify account")
        .inner_size(900.0, 720.0)
        .build()
        .map_err(|e| Error::Other(e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod profile_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn maps_profile_and_handles_missing_avatars() {
        let data = json!({"data":{"me":{"profile":{"name":" Alex ", "username":"other",
            "avatar":{"sources":[{"url":"https://i.scdn.co/a","width":50},{"url":"https://i.scdn.co/b","width":300}]}
        }}}});
        let profile = parse_profile(&data).unwrap();
        assert_eq!(
            serde_json::to_value(profile).unwrap(),
            json!({"name":"Alex","image":"https://i.scdn.co/b","account":"other"})
        );
        let fallback =
            parse_profile(&json!({"data":{"me":{"profile":{"username":"name"}}}})).unwrap();
        assert_eq!(fallback.name, "name");
        assert!(fallback.image.is_none());
        assert!(parse_profile(&json!({})).is_err());
    }

    #[test]
    fn never_uses_a_display_name_to_restore_an_account_queue() {
        let mut data = json!({"data":{"me":{"profile":{"name":"Alex"}}}});
        assert!(parse_profile(&data).unwrap().account.is_none());
        data["data"]["me"]["profile"]["uri"] = json!("spotify:user:stable");
        assert_eq!(
            parse_profile(&data).unwrap().account.as_deref(),
            Some("stable")
        );
    }
}
