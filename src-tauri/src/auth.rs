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

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub const CAPTURE_SCRIPT: &str = r#"
(() => {
  if (location.hostname !== "open.spotify.com") return;
  if (window.__sscCaptureInstalled) return;
  window.__sscCaptureInstalled = true;
  const invoke = (name, args) => window.__TAURI_INTERNALS__?.invoke(name, args).catch(() => {});
  const sendIdentity = (value) => {
    if (!value || !value.accessToken) return;
    invoke("spotify_identity", {
      accessToken: value.accessToken,
      clientToken: value.clientToken || "",
      expiresAtMs: value.accessTokenExpirationTimestampMs || Date.now() + 1800000,
      anonymous: Boolean(value.isAnonymous)
    });
  };
  const consume = (url, text) => {
    try {
      const body = JSON.parse(text);
      if (url.includes("/api/token")) sendIdentity(body);
      if (url.includes("clienttoken") && body.granted_token?.token) {
        window.__sscClientToken = body.granted_token.token;
        if (window.__sscLastIdentity) {
          window.__sscLastIdentity.clientToken = window.__sscClientToken;
          sendIdentity(window.__sscLastIdentity);
        }
      }
      if (url.includes("/api/token") && body.accessToken) {
        window.__sscLastIdentity = body;
        body.clientToken = window.__sscClientToken || "";
        sendIdentity(body);
      }
    } catch (_) {}
  };
  const originalFetch = window.fetch;
  window.fetch = function (...args) {
    const url = typeof args[0] === "string" ? args[0] : args[0]?.url || "";
    const result = originalFetch.apply(this, args);
    if (url.includes("/api/token") || url.includes("clienttoken")) {
      result.then((response) => response.clone().text()).then((text) => consume(url, text)).catch(() => {});
    }
    return result;
  };
  const originalOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (method, url) {
    const target = String(url);
    if (target.includes("/api/token") || target.includes("clienttoken")) {
      this.addEventListener("load", () => consume(target, this.responseText));
    }
    return originalOpen.apply(this, arguments);
  };

  const text = (selector) => document.querySelector(selector)?.textContent?.trim() || "";
  const seconds = (value) => {
    const parts = value.split(":").map(Number);
    return parts.reduce((total, part) => total * 60 + (Number.isFinite(part) ? part : 0), 0);
  };
  const snapshot = () => {
    const widget = document.querySelector('[data-testid="now-playing-widget"]');
    const link = widget?.querySelector('a[href*="/track/"]');
    const title = link?.textContent?.trim();
    const id = link?.getAttribute("href")?.match(/\/track\/([A-Za-z0-9]+)/)?.[1];
    if (!title || !id) {
      invoke("spotify_playback_update", { stateUpdate: null });
      return;
    }
    const artist = [...(widget?.querySelectorAll('a[href*="/artist/"]') || [])]
      .map((node) => node.textContent?.trim()).filter(Boolean).join(", ");
    const durationText = text('[data-testid="playback-duration"]');
    const positionText = text('[data-testid="playback-position"]');
    const pause = document.querySelector('[data-testid="control-button-playpause"]');
    const volume = document.querySelector('input[data-testid="volume-bar"]');
    const shuffle = document.querySelector('[data-testid="control-button-shuffle"]');
    const repeat = document.querySelector('[data-testid="control-button-repeat"]');
    const playButton = document.querySelector('[data-testid="control-button-playpause"]');
    const requestedTrack = location.pathname.match(/^\/track\/([A-Za-z0-9]+)/)?.[1];
    if (requestedTrack === id && new URLSearchParams(location.search).has("ssc_autoplay")
        && (playButton?.getAttribute("aria-label") || "").toLowerCase().includes("play")) {
      playButton.click();
      history.replaceState(null, "", location.pathname);
    }
    invoke("spotify_playback_update", {
      stateUpdate: {
        track: {
          uri: `spotify:track:${id}`,
          title,
          artist,
          album: "",
          durationMs: Math.round(seconds(durationText) * 1000),
          artwork: widget?.querySelector("img")?.src || null
        },
        playing: (pause?.getAttribute("aria-label") || "").toLowerCase().includes("pause"),
        positionMs: Math.round(seconds(positionText) * 1000),
        volume: Math.round(Number(volume?.value || 50)),
        shuffle: shuffle?.getAttribute("aria-pressed") === "true",
        repeat: repeat?.getAttribute("aria-pressed") === "true"
      }
    });
  };
  window.__sscControl = (action, value) => {
    const click = (selector) => document.querySelector(selector)?.click();
    const range = (selector, next) => {
      const input = document.querySelector(selector);
      if (!input) return;
      input.value = String(next);
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.dispatchEvent(new Event("change", { bubbles: true }));
    };
    const seek = (positionMs) => {
      const bar = document.querySelector('[data-testid="playback-progressbar"]');
      const durationMs = seconds(text('[data-testid="playback-duration"]')) * 1000;
      if (!bar || !durationMs) return;
      const bounds = bar.getBoundingClientRect();
      const ratio = Math.max(0, Math.min(1, Number(positionMs) / durationMs));
      const x = bounds.left + bounds.width * ratio;
      const y = bounds.top + bounds.height / 2;
      bar.dispatchEvent(new MouseEvent("click", { bubbles: true, clientX: x, clientY: y }));
    };
    if (action === "toggle") click('[data-testid="control-button-playpause"]');
    else if (action === "next") click('[data-testid="control-button-skip-forward"]');
    else if (action === "previous") click('[data-testid="control-button-skip-back"]');
    else if (action === "seek") seek(value);
    else if (action === "volume") range('input[data-testid="volume-bar"]', value);
    else if (action === "shuffle") {
      const button = document.querySelector('[data-testid="control-button-shuffle"]');
      if (button && (button.getAttribute("aria-pressed") === "true") !== Boolean(value)) button.click();
    } else if (action === "repeat") {
      const button = document.querySelector('[data-testid="control-button-repeat"]');
      if (button && !Boolean(value) && button.getAttribute("aria-pressed") === "true") {
        button.click();
        setTimeout(() => {
          if (button.getAttribute("aria-pressed") === "true") button.click();
        }, 150);
      } else if (button && Boolean(value) && button.getAttribute("aria-pressed") !== "true") {
        button.click();
      }
    }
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
