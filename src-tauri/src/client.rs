use std::process::Command;

use crate::{
    error::{Error, Result},
    models::{NowPlaying, PlayerAction},
};

/// Talks to the Spotify app on this Mac through AppleScript.
pub struct MySpotifyClient;

impl MySpotifyClient {
    pub fn validate_uri(uri: &str) -> Result<String> {
        let trimmed = uri.trim();
        let valid_prefixes = [
            "spotify:track:",
            "spotify:album:",
            "spotify:playlist:",
            "spotify:episode:",
            "spotify:show:",
        ];

        if !valid_prefixes.iter().any(|p| trimmed.starts_with(p)) {
            return Err(Error::InvalidInput("invalid uri"));
        }

        // Letters and digits only, so nothing else can ride along in the URI.
        let id = trimmed.splitn(3, ':').nth(2).unwrap_or("");
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(Error::InvalidInput("invalid uri id"));
        }

        Ok(trimmed.to_string())
    }

    pub fn now_playing(&self) -> Result<Option<NowPlaying>> {
        // TODO: ask Spotify for its state and current track with run_script.
        // Return Ok(None) when it's closed or stopped, or Ok(Some(state)).
        // Check `application "Spotify" is running` first, or the script opens it.
        Err(Error::NotImplemented("now_playing"))
    }

    pub fn player_control(&self, action: PlayerAction) -> Result<()> {
        let _ = action;
        // TODO: match on PlayerAction (Toggle, Next, Previous, Seek, Volume, Shuffle, Repeat)
        // and run one script for each.
        Err(Error::NotImplemented("player_control"))
    }

    pub fn play_uri(&self, uri: String) -> Result<()> {
        let _valid_uri = Self::validate_uri(&uri)?;
        // TODO: start _valid_uri with run_script.
        Err(Error::NotImplemented("play_uri"))
    }
}

/// Runs an AppleScript and returns what it prints. The script reads `args`
/// through `on run argv`; pass values there instead of pasting them into it.
#[allow(dead_code)] // remove once a function above uses it
fn run_script(script: &str, args: &[&str]) -> Result<String> {
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", script, "--"])
        .args(args)
        .output()?;
    if !out.status.success() {
        let message = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(Error::Other(message));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.strip_suffix('\n').unwrap_or(&text).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_uris() {
        let ok = |uri| MySpotifyClient::validate_uri(uri).is_ok();
        assert!(ok(" spotify:track:abc123 "));
        assert!(!ok("spotify:track:"));
        assert!(!ok("spotify:track:abc:def"));
        assert!(!ok("spotify:track:abc\" & quit"));
        assert!(!ok("https://example.com"));
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn passes_script_arguments_as_text() {
        let echo = "on run argv\nreturn item 1 of argv\nend run";
        let tricky = "-x \" & quit";
        assert_eq!(run_script(echo, &[tricky]).unwrap(), tricky);
        assert!(matches!(
            run_script("error \"nope\"", &[]),
            Err(Error::Other(message)) if message.contains("nope")
        ));
    }
}
