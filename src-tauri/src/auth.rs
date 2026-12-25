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
  if (location.hostname !== "open.spotify.com") return;
  if (window.__sscCaptureInstalled) return;
  window.__sscCaptureInstalled = true;
  const invoke = (name, args) => window.__TAURI_INTERNALS__?.invoke(name, args).catch((error) => console.error("SSC auth:", error));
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
