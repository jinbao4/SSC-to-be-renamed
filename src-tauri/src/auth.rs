use serde::{Deserialize, Serialize};

// Old Keychain entries have a deadline but no information about its source.
// Never infer a source from its distance to the current time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExpirySource {
    Reported,
    // Read-only compatibility with deadlines guessed by older SSC versions.
    Estimated,
    // A login without a deadline is valid only in memory. Never serialize it.
    #[serde(skip)]
    SessionOnly,
    #[default]
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Identity {
    pub access_token: String,
    pub client_token: String,
    pub expires_at_ms: Option<u64>,
    #[serde(default)]
    pub expiry_source: ExpirySource,
    pub anonymous: bool,
}

impl Identity {
    pub fn complete(&self) -> bool {
        !self.anonymous
            && !self.access_token.trim().is_empty()
            && !self.client_token.trim().is_empty()
            && self.access_token.len() <= 8192
            && self.client_token.len() <= 8192
    }

    pub fn usable(&self) -> bool {
        self.usable_at(now_ms())
    }

    pub fn usable_at(&self, now: u64) -> bool {
        self.complete()
            && match (self.expiry_source, self.expires_at_ms) {
                (ExpirySource::SessionOnly, None) => true,
                (ExpirySource::SessionOnly, Some(_)) | (_, None) => false,
                (_, Some(end)) => now < end,
            }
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
  if (window.__sscPlaybackCaptureEnabled === undefined) {
    window.__sscPlaybackCaptureEnabled = true;
  }

  const invoke = (name, args) => {
    const pending = window.__TAURI_INTERNALS__?.invoke(name, args);
    if (!pending || typeof pending.then !== "function") {
      console.error(`SSC auth: ${name} could not be sent to SSC`);
      return Promise.resolve(false);
    }
    return pending.catch((error) => {
      console.error(`SSC auth: ${name} failed`, error);
      return false;
    });
  };

  // Missing expiry metadata must not displace a reported deadline, including
  // while an earlier notification is still pending.
  let hasReportedExpiry = false;
  const sendIdentity = (value) => {
    if (!value || !value.accessToken) return Promise.resolve(false);
    const expiresAtMs = value.accessTokenExpirationTimestampMs ?? null;
    if (!value.isAnonymous) {
      if (expiresAtMs === null && hasReportedExpiry) return Promise.resolve(false);
      if (expiresAtMs !== null) hasReportedExpiry = true;
    }
    const identity = {
      ...value,
      clientToken: value.clientToken || window.__sscClientToken || "",
    };
    const pending = window.__TAURI_INTERNALS__?.invoke("spotify_identity", {
      accessToken: identity.accessToken,
      clientToken: identity.clientToken,
      expiresAtMs,
      anonymous: Boolean(identity.isAnonymous),
    });
    if (!pending || typeof pending.then !== "function") {
      console.error("SSC auth: identity could not be sent to SSC");
      return Promise.resolve(false);
    }
    return pending.then(() => {
      if (!identity.isAnonymous && expiresAtMs === null && hasReportedExpiry) return false;
      if (identity.isAnonymous) {
        delete window.__sscLastIdentity;
      } else if (!identity.clientToken && window.__sscClientToken) {
        return sendIdentity({ ...identity, clientToken: window.__sscClientToken });
      } else {
        window.__sscLastIdentity = identity;
      }
      return true;
    }).catch((error) => {
      console.error("SSC auth: identity was not saved by SSC", error);
      return false;
    });
  };

  const captureBearer = (url, headers) => {
    try {
      const host = new URL(url, location.href).hostname;
      if (
        !host.endsWith(".spotify.com") ||
        !document.querySelector('[data-testid="user-widget-link"]')
      ) return;
      const authorization = new Headers(headers).get("authorization") || "";
      const token = authorization.match(/^Bearer\s+(.+)$/i)?.[1];
      if (!token) return;
      if (window.__sscDebug) window.__sscDebug.bearerRequests++;
      sendIdentity({
        accessToken: token,
        clientToken: window.__sscClientToken || "",
        isAnonymous: false,
      });
    } catch (_) {}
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

  const findValue = (value, names) => {
    if (!value || typeof value !== "object") return null;
    for (const name of names) {
      if (value[name] !== undefined && value[name] !== null) return value[name];
    }
    for (const [key, nested] of Object.entries(value)) {
      if (key === "granted_token") continue;
      const candidate = findValue(nested, names);
      if (candidate !== null) return candidate;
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
        const expirationMs = Number(
          findValue(body, ["accessTokenExpirationTimestampMs"])
        );
        const expiration = Number(findValue(body, ["expiration"]));
        const expiresIn = Number(findValue(body, ["expiresIn", "expires_in"]));
        let expiresAt = null;
        if (expirationMs > 0) {
          expiresAt = expirationMs;
        } else if (expiration > 0) {
          expiresAt = expiration < 1000000000000 ? expiration * 1000 : expiration;
        } else if (expiresIn > 0) {
          expiresAt = Date.now() + expiresIn * 1000;
        }
        sendIdentity({
          accessToken: token,
          clientToken: findValue(body, ["clientToken", "client_token"]) ||
            window.__sscClientToken || "",
          accessTokenExpirationTimestampMs: expiresAt,
          isAnonymous: Boolean(findValue(body, ["isAnonymous", "is_anonymous"])),
        });
      } else if (body && typeof body === "object") {
        if (window.__sscLastIdentity && window.__sscClientToken) {
          sendIdentity({
            ...window.__sscLastIdentity,
            clientToken: window.__sscClientToken,
          });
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
    captureBearer(url, args[1]?.headers || args[0]?.headers || {});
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
    this.__sscUrl = target;
    if (
      target.includes("/api/token") ||
      target.includes("clienttoken") ||
      target.includes("open.spotify.com")
    ) {
      this.addEventListener("load", () => consume(this.responseText));
    }
    return originalOpen.apply(this, arguments);
  };

  const originalSetRequestHeader = XMLHttpRequest.prototype.setRequestHeader;
  XMLHttpRequest.prototype.setRequestHeader = function (name, value) {
    if (String(name).toLowerCase() === "authorization") {
      captureBearer(this.__sscUrl || location.href, [[name, value]]);
    }
    return originalSetRequestHeader.apply(this, arguments);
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
    if (!window.__sscPlaybackCaptureEnabled || location.hostname !== "open.spotify.com") return;
    const widget =
      document.querySelector('[data-testid="now-playing-widget"]') ||
      document.querySelector('[data-testid="now-playing-bar"]');
    const link =
      widget?.querySelector('a[href*="/track/"]') ||
      document.querySelector('[data-testid="context-item-link"][href*="/track/"]');
    const title = link?.textContent?.trim();
    const id = link?.getAttribute("href")?.match(/\/track\/([A-Za-z0-9]+)/)?.[1];
    window.__sscPlaybackTrackFound = Boolean(title && id);
    if (!title || !id) {
      invoke("spotify_playback_update", { stateUpdate: null });
      return;
    }
    const info = widget || link.closest('[data-testid="context-item-link"]')?.parentElement?.parentElement;
    const artist = [...(info?.querySelectorAll('a[href*="/artist/"]') || [])]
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
          artwork:
            widget?.querySelector("img")?.src ||
            document.querySelector('[data-testid="cover-art-image"]')?.src ||
            null,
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
    fn only_an_explicit_in_memory_session_can_lack_a_deadline() {
        let mut login = Identity {
            access_token: "test".into(),
            client_token: "client".into(),
            expires_at_ms: None,
            expiry_source: ExpirySource::SessionOnly,
            anonymous: false,
        };
        assert!(login.usable_at(u64::MAX));
        assert!(serde_json::to_vec(&login).is_err());
        for source in [
            ExpirySource::Reported,
            ExpirySource::Estimated,
            ExpirySource::Unknown,
        ] {
            login.expiry_source = source;
            assert!(!login.usable_at(0));
        }
    }

    #[test]
    fn signed_in_identity_is_usable_only_before_expiry() {
        let future = now_ms() + 60_000;
        let identity = Identity {
            access_token: "token".into(),
            client_token: "client".into(),
            expires_at_ms: Some(future),
            expiry_source: ExpirySource::Reported,
            anonymous: false,
        };
        assert!(identity.usable_at(future - 1));
        assert!(!identity.usable_at(future));
        assert!(!identity.usable_at(future + 1));
        assert!(
            !Identity {
                anonymous: true,
                ..identity.clone()
            }
            .usable()
        );
        assert!(
            !Identity {
                expires_at_ms: Some(0),
                ..identity
            }
            .usable()
        );
    }
}
