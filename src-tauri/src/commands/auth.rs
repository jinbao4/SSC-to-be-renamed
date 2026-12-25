use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, webview::PageLoadEvent};

use crate::{
    auth::{CAPTURE_SCRIPT, Identity},
    debug,
    error::{Error, Result},
    models::NowPlaying,
    state::AppState,
};

const AUTH_WINDOW: &str = "spotify-auth";
// Desktop Safari, so open.spotify.com serves its full player instead of the
// phone layout (which has no player bar).
const DESKTOP_USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.6 Safari/605.1.15";
const LOGIN_URL: &str =
    "https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F";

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
        .initialization_script(CAPTURE_SCRIPT);
    if cfg!(debug_assertions) {
        builder = builder
            .initialization_script(debug::WATCH_SCRIPT)
            .on_page_load(|_, page| {
                if matches!(page.event(), PageLoadEvent::Finished) {
                    debug::page_loaded(page.url());
                }
            });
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

#[tauri::command]
pub fn sign_out(state: State<'_, AppState>) -> Result<()> {
    *state
        .identity
        .lock()
        .map_err(|_| Error::Other("authentication state is unavailable".into()))? = None;
    *state
        .now_playing
        .lock()
        .map_err(|_| Error::Other("playback state is unavailable".into()))? = None;
    let player = state
        .web_player
        .lock()
        .map_err(|_| Error::Other("Spotify player state is unavailable".into()))?
        .clone();
    if let Some(window) = player {
        window
            .navigate(
                "https://accounts.spotify.com/logout"
                    .parse::<tauri::Url>()
                    .map_err(|error| Error::Other(error.to_string()))?,
            )
            .map_err(|error| Error::Other(error.to_string()))?;
    }
    Ok(())
}

#[tauri::command]
pub fn spotify_identity(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    access_token: String,
    client_token: String,
    expires_at_ms: u64,
    anonymous: bool,
) -> Result<()> {
    ensure_spotify_auth_origin(&window)?;
    if access_token.is_empty() || access_token.len() > 8192 || client_token.len() > 8192 {
        return Err(Error::InvalidInput("invalid Spotify identity"));
    }

    let close_after_save =
        !anonymous && !access_token.trim().is_empty() && !client_token.trim().is_empty();
    let mut current = state
        .identity
        .lock()
        .map_err(|_| Error::Other("authentication state is unavailable".into()))?;
    let mut web_player = state
        .web_player
        .lock()
        .map_err(|_| Error::Other("Spotify player state is unavailable".into()))?;
    let mut now_playing = state
        .now_playing
        .lock()
        .map_err(|_| Error::Other("playback state is unavailable".into()))?;
    *current = if anonymous {
        None
    } else {
        Some(Identity {
            access_token,
            client_token,
            expires_at_ms,
            anonymous,
        })
    };
    let should_close = close_after_save && web_player.take().is_some();
    if should_close {
        *now_playing = None;
    }
    drop(current);
    drop(web_player);
    drop(now_playing);

    if should_close {
        let window = window.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if let Err(error) = window.close() {
                eprintln!("SSC auth: could not close Spotify window: {error}");
            }
        });
    }

    Ok(())
}

#[tauri::command]
pub fn spotify_playback_update(
    window: tauri::WebviewWindow,
    state: State<'_, AppState>,
    state_update: Option<NowPlaying>,
) -> Result<()> {
    ensure_spotify_auth_origin(&window)?;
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
    *state
        .now_playing
        .lock()
        .map_err(|_| Error::Other("playback state is unavailable".into()))? = state_update;
    Ok(())
}

#[tauri::command]
pub fn now_playing(state: State<'_, AppState>) -> Result<Option<NowPlaying>> {
    state.now_playing()
}

/// Whether SSC currently holds a usable Spotify identity. Returns a plain
/// boolean only -- no token or account detail ever crosses to the frontend.
#[tauri::command]
pub fn auth_status(state: State<'_, AppState>) -> bool {
    state.identity().is_ok()
}

fn ensure_spotify_auth_origin(window: &tauri::WebviewWindow) -> Result<()> {
    if window.label() != AUTH_WINDOW
        || window
            .url()
            .map_err(|error| Error::Other(error.to_string()))?
            .host_str()
            != Some("open.spotify.com")
    {
        return Err(Error::InvalidInput(
            "Spotify identity source is not trusted",
        ));
    }
    Ok(())
}
