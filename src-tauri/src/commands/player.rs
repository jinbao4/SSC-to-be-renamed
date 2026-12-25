//! Player commands sent to the embedded Spotify web player.
use tauri::State;

use crate::{
    client::validate_uri,
    error::{Error, Result},
    models::{NowPlaying, PlayerAction},
    state::AppState,
};

/// What the embedded Spotify web player is playing, if anything.
#[tauri::command(async)]
pub fn now_playing(state: State<'_, AppState>) -> Result<Option<NowPlaying>> {
    state.now_playing()
}

/// Play/pause, skip, seek, volume, shuffle and repeat.
#[tauri::command(async)]
pub fn player_control(state: State<'_, AppState>, action: PlayerAction) -> Result<()> {
    let script = control_script(action)?;
    state
        .web_player()?
        .eval(&script)
        .map_err(|error| Error::Other(error.to_string()))
}

fn control_script(action: PlayerAction) -> Result<String> {
    let (name, value) = match action {
        PlayerAction::Toggle => ("toggle", None),
        PlayerAction::Next => ("next", None),
        PlayerAction::Previous => ("previous", None),
        PlayerAction::Seek(position) => ("seek", Some(serde_json::json!(position))),
        PlayerAction::Volume(volume) if volume <= 100 => {
            ("volume", Some(serde_json::json!(volume)))
        }
        PlayerAction::Volume(_) => return Err(Error::InvalidInput("volume must be 0 to 100")),
        PlayerAction::Shuffle(enabled) => ("shuffle", Some(serde_json::json!(enabled))),
        PlayerAction::Repeat(enabled) => ("repeat", Some(serde_json::json!(enabled))),
    };
    let name = serde_json::to_string(name).map_err(|error| Error::Other(error.to_string()))?;
    let value = value
        .map(|value| serde_json::to_string(&value))
        .transpose()
        .map_err(|error| Error::Other(error.to_string()))?
        .unwrap_or_else(|| "null".into());
    Ok(format!("window.__sscControl?.({name}, {value});"))
}

/// Start a track, album or playlist.
#[tauri::command(async)]
pub fn play_uri(state: State<'_, AppState>, uri: String) -> Result<()> {
    let valid_uri = validate_uri(&uri)?;
    let mut parts = valid_uri.split(':');
    let scheme = parts.next();
    let kind = parts
        .next()
        .ok_or(Error::InvalidInput("invalid Spotify URI"))?;
    let id = parts
        .next()
        .ok_or(Error::InvalidInput("invalid Spotify URI"))?;
    if scheme != Some("spotify") || parts.next().is_some() {
        return Err(Error::InvalidInput("invalid Spotify URI"));
    }
    state
        .web_player()?
        .navigate(
            format!("https://open.spotify.com/{kind}/{id}?ssc_autoplay=1")
                .parse::<tauri::Url>()
                .map_err(|error| Error::Other(error.to_string()))?,
        )
        .map_err(|error| Error::Other(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_script_preserves_boolean_values_and_checks_volume() {
        assert_eq!(
            control_script(PlayerAction::Shuffle(false)).unwrap(),
            r#"window.__sscControl?.("shuffle", false);"#
        );
        assert!(matches!(
            control_script(PlayerAction::Volume(101)),
            Err(Error::InvalidInput(_))
        ));
    }
}
