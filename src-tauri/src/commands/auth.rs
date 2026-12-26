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
                eprintln!("Marble auth: could not close Spotify window: {error}");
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

/// Whether Marble currently holds a usable Spotify identity. Returns a plain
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

#[derive(serde::Serialize)]
pub struct Profile {
    name: String,
    image: Option<String>,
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
    Ok(Profile {
        name: name.to_owned(),
        image,
    })
}

#[tauri::command]
pub async fn spotify_profile(state: State<'_, AppState>) -> Result<Profile> {
    let result = state
        .pathfinder(
            "profileAttributes",
            "08ffb4730af3746e04a8301396f20875dbbce10c75243803091a9274eacc8ac0",
            serde_json::json!({}),
        )
        .await?;
    let profile = parse_profile(&result)?;
    debug::log(if profile.image.is_some() {
        "Profile loaded with avatar"
    } else {
        "Profile loaded without avatar"
    });
    Ok(profile)
}

// Spotify manages account changes in its own window, without Marble's sign-in scripts or commands.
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
    fn maps_only_display_fields_and_handles_missing_avatars() {
        let data = json!({"data":{"me":{"profile":{"name":" Alex ", "username":"other",
            "avatar":{"sources":[{"url":"https://i.scdn.co/a","width":50},{"url":"https://i.scdn.co/b","width":300}]}
        }}}});
        let profile = parse_profile(&data).unwrap();
        assert_eq!(
            serde_json::to_value(profile).unwrap(),
            json!({"name":"Alex","image":"https://i.scdn.co/b"})
        );
        let fallback =
            parse_profile(&json!({"data":{"me":{"profile":{"username":"name"}}}})).unwrap();
        assert_eq!(fallback.name, "name");
        assert!(fallback.image.is_none());
        assert!(parse_profile(&json!({})).is_err());
    }
}
