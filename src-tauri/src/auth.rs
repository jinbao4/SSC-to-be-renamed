use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub access_token: String,
    pub client_token: String,
    pub expires_at_ms: u64,
    pub anonymous: bool,
}

impl Identity {
    pub fn usable(&self) -> bool {
        !self.access_token.is_empty()
            && !self.anonymous
            && self.expires_at_ms > now_ms().saturating_add(30_000)
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub const CAPTURE_SCRIPT: &str = r#"
(() => {
  if (window.__sscCaptureInstalled) return;
  window.__sscCaptureInstalled = true;

  const invoke = (name, args) =>
    window.__TAURI_INTERNALS__?.invoke(name, args).catch((error) =>
      console.error("SSC auth:", error)
    );

  const sendIdentity = (value) => {
    if (!value || !value.accessToken) return;
    invoke("spotify_identity", {
      accessToken: value.accessToken,
      clientToken: value.clientToken || "",
      expiresAtMs: value.accessTokenExpirationTimestampMs || Date.now() + 1800000,
      anonymous: Boolean(value.isAnonymous),
    });
  };

  const findToken = (value, names) => {
    if (!value || typeof value !== "object") return null;
    for (const name of names) {
      const candidate = value[name];
      if (typeof candidate === "string" && candidate.length > 0) return candidate;
    }
    for (const [key, nested] of Object.entries(value)) {
      if (key === "granted_token" || key === "clientToken" || key === "client_token") continue;
      const candidate = findToken(nested, names);
      if (candidate) return candidate;
    }
    return null;
  };

  const consume = (text) => {
    try {
      const body = JSON.parse(text);
      if (body.granted_token?.token) {
        window.__sscClientToken = body.granted_token.token;
      }

      const token =
        findToken(body, ["accessToken", "access_token"]) ||
        findToken(body, ["token"]) ||
        null;

      if (token) {
        window.__sscLastIdentity = {
          accessToken: token,
          clientToken: body.clientToken || window.__sscClientToken || "",
          accessTokenExpirationTimestampMs:
            body.accessTokenExpirationTimestampMs || Date.now() + 1800000,
          isAnonymous: Boolean(body.isAnonymous),
        };
        sendIdentity(window.__sscLastIdentity);
      } else if (body && typeof body === "object") {
        if (window.__sscLastIdentity && window.__sscClientToken) {
          window.__sscLastIdentity.clientToken = window.__sscClientToken;
          sendIdentity(window.__sscLastIdentity);
        }
        window.__sscLastTokenResponseKeys = Object.keys(body);
        console.debug(
          "SSC auth: JSON response without an access token; top-level keys:",
          window.__sscLastTokenResponseKeys
        );
      }
    } catch (_) {}
  };

  const originalFetch = window.fetch;
  window.fetch = function (...args) {
    const url = typeof args[0] === "string" ? args[0] : args[0]?.url || "";
    const result = originalFetch.apply(this, args);
    if (
      url.includes("/api/token") ||
      url.includes("clienttoken") ||
      url.includes("open.spotify.com")
    ) {
      result
        .then((response) => response.clone().text())
        .then((text) => consume(text))
        .catch(() => {});
    }
    return result;
  };

  const originalOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (method, url) {
    const target = String(url);
    if (
      target.includes("/api/token") ||
      target.includes("clienttoken") ||
      target.includes("open.spotify.com")
    ) {
      this.addEventListener("load", () => consume(this.responseText));
    }
    return originalOpen.apply(this, arguments);
  };

  const text = (selector) =>
    document.querySelector(selector)?.textContent?.trim() || "";

  const seconds = (value) => {
    const parts = value.split(":").map(Number);
    return parts.reduce(
      (total, part) => total * 60 + (Number.isFinite(part) ? part : 0),
      0
    );
  };

  const snapshot = () => {
    if (location.hostname !== "open.spotify.com") return;
    const widget = document.querySelector('[data-testid="now-playing-widget"]');
    const link = widget?.querySelector('a[href*="/track/"]');
    const title = link?.textContent?.trim();
    const id = link?.getAttribute("href")?.match(/\/track\/([A-Za-z0-9]+)/)?.[1];
    if (!title || !id) {
      invoke("spotify_playback_update", { stateUpdate: null });
      return;
    }
    const artist = [...(widget?.querySelectorAll('a[href*="/artist/"]') || [])]
      .map((node) => node.textContent?.trim())
      .filter(Boolean)
      .join(", ");
    const durationText = text('[data-testid="playback-duration"]');
    const positionText = text('[data-testid="playback-position"]');
    const pause = document.querySelector('[data-testid="control-button-playpause"]');
    const volume = document.querySelector('input[data-testid="volume-bar"]');
    const shuffle = document.querySelector('[data-testid="control-button-shuffle"]');
    const repeat = document.querySelector('[data-testid="control-button-repeat"]');

    invoke("spotify_playback_update", {
      stateUpdate: {
        track: {
          uri: `spotify:track:${id}`,
          title,
          artist,
          album: "",
          durationMs: Math.round(seconds(durationText) * 1000),
          artwork: widget?.querySelector("img")?.src || null,
        },
        playing: (pause?.getAttribute("aria-label") || "")
          .toLowerCase()
          .includes("pause"),
        positionMs: Math.round(seconds(positionText) * 1000),
        volume: Math.round(Number(volume?.value || 50)),
        shuffle: shuffle?.getAttribute("aria-pressed") === "true",
        repeat: repeat?.getAttribute("aria-pressed") === "true",
      },
    });
  };

  setInterval(snapshot, 1000);
  document.addEventListener("click", () => setTimeout(snapshot, 250));
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_in_identity_is_usable_only_before_expiry() {
        let future = now_ms() + 60_000;
        let identity = Identity {
            access_token: "token".into(),
            client_token: "client".into(),
            expires_at_ms: future,
            anonymous: false,
        };
        assert!(identity.usable());
        assert!(
            !Identity {
                anonymous: true,
                ..identity.clone()
            }
            .usable()
        );
        assert!(
            !Identity {
                expires_at_ms: 0,
                ..identity
            }
            .usable()
        );
    }
}
