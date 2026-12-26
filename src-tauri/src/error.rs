use serde::Serialize;

pub type Result<T> = std::result::Result<T, Error>;

/// Reaches the frontend as `{ kind, message }`.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum Error {
    /// The command exists but its body hasn't been written yet.
    NotImplemented(&'static str),
    InvalidInput(&'static str),
    SessionEnded(&'static str),
    TrackUnavailable(&'static str),
    /// Seconds until another playback request is worth making.
    /// `estimated` is set when Spotify gave no wait and Marble suggests one.
    PlaybackLimited {
        seconds: u64,
        estimated: bool,
    },
    Network(String),
    Other(String),
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Self::Network(e.to_string())
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Other(e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_for_the_frontend() {
        assert_eq!(
            serde_json::to_value(Error::NotImplemented("search")).unwrap(),
            serde_json::json!({ "kind": "not_implemented", "message": "search" })
        );
    }
}
