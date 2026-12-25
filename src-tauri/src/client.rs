use crate::error::{Error, Result};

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

    let id = trimmed.splitn(3, ':').nth(2).unwrap_or("");
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(Error::InvalidInput("invalid uri id"));
    }

    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_uris() {
        let ok = |uri| validate_uri(uri).is_ok();
        assert!(ok(" spotify:track:abc123 "));
        assert!(!ok("spotify:track:"));
        assert!(!ok("spotify:track:abc:def"));
        assert!(!ok("spotify:track:abc\" & quit"));
        assert!(!ok("https://example.com"));
    }
}
