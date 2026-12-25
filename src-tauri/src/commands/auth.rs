use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};

use crate::{
    auth::{CAPTURE_SCRIPT, Identity},
    error::{Error, Result},
    models::NowPlaying,
    state::AppState,
};

const AUTH_WINDOW: &str = "spotify-auth";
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
    let window = WebviewWindowBuilder::new(&app, AUTH_WINDOW, WebviewUrl::External(url))
        .title("Spotify sign in")
        .inner_size(1024.0, 720.0)
        .initialization_script(CAPTURE_SCRIPT)
        .build()
        .map_err(|error| Error::Other(error.to_string()))?;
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

    let mut current = state
        .identity
        .lock()
        .map_err(|_| Error::Other("authentication state is unavailable".into()))?;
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
