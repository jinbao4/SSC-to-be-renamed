use crate::error::{Error, Result};
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub async fn open_spotify_settings() -> Result<()> {
    // This is a fixed destination. Never forward a URL from the webview to the OS.
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("/usr/bin/open")
        .arg("spotify:preferences")
        .status();
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("explorer.exe")
        .arg("spotify:preferences")
        .status();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let status = std::process::Command::new("xdg-open")
        .arg("spotify:preferences")
        .status();
    if status.is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err(Error::Other(
            "Couldn’t open Spotify. Open Settings from your profile in the Spotify desktop app."
                .into(),
        ))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub enum ProxyKind {
    #[default]
    System,
    #[serde(rename = "No proxy")]
    None,
    #[serde(rename = "HTTP")]
    Http,
    #[serde(rename = "SOCKS4")]
    Socks4,
    #[serde(rename = "SOCKS5")]
    Socks5,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProxyConfig {
    kind: ProxyKind,
    address: String,
}

impl ProxyConfig {
    fn proxy(&self) -> Result<Option<reqwest::Proxy>> {
        let scheme = match self.kind {
            ProxyKind::System | ProxyKind::None => return Ok(None),
            ProxyKind::Http => "http",
            ProxyKind::Socks4 => "socks4",
            ProxyKind::Socks5 => "socks5h",
        };
        let invalid =
            || Error::InvalidInput("Enter a proxy host and port, for example localhost:8080.");
        let address = self.address.trim();
        let (host, port) = address.rsplit_once(':').ok_or_else(invalid)?;
        if host.is_empty()
            || address.contains(['/', '@', '?', '#', '\\', '%'])
            || address.chars().any(char::is_whitespace)
            || !port.parse::<u16>().is_ok_and(|port| port > 0)
        {
            return Err(invalid());
        }
        let url = reqwest::Url::parse(&format!("{scheme}://{address}")).map_err(|_| invalid())?;
        if url.host().is_none() {
            return Err(invalid());
        }
        reqwest::Proxy::all(url).map(Some).map_err(|_| invalid())
    }

    fn client(&self) -> Result<reqwest::Client> {
        let mut builder = reqwest::Client::builder()
            .user_agent(concat!("ssc/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(15));
        if let Some(proxy) = self.proxy()? {
            builder = builder.proxy(proxy);
        } else if matches!(self.kind, ProxyKind::None) {
            builder = builder.no_proxy();
        }
        Ok(builder.build()?)
    }
}

pub struct Network {
    file: Option<PathBuf>,
    config: ProxyConfig,
    pub client: reqwest::Client,
}

impl Network {
    pub fn load(file: Option<PathBuf>) -> Self {
        let config: ProxyConfig = file
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let (config, client) = match config.client() {
            Ok(client) => (config, client),
            Err(_) => (ProxyConfig::default(), reqwest::Client::new()),
        };
        Self {
            file,
            config,
            client,
        }
    }
}

#[tauri::command]
pub fn proxy_settings(
    state: State<'_, AppState>,
    config: Option<ProxyConfig>,
) -> Result<ProxyConfig> {
    let mut network = state
        .network
        .lock()
        .map_err(|_| Error::Other("Network settings unavailable".into()))?;
    if let Some(mut config) = config {
        if matches!(config.kind, ProxyKind::System | ProxyKind::None) {
            config.address.clear();
        }
        let client = config.client()?;
        let path = network
            .file
            .as_ref()
            .ok_or(Error::InvalidInput("Configuration storage unavailable."))?;
        let bytes = serde_json::to_vec(&config).map_err(|e| Error::Other(e.to_string()))?;
        std::fs::write(path, bytes)?;
        network.config = config;
        network.client = client;
    }
    Ok(network.config.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_proxy_without_contacting_it() {
        for address in [
            "",
            "host",
            ":80",
            "host:0",
            "host:65536",
            "foo:pass@host:80",
            "host/path:80",
            "http://host:80",
        ] {
            assert!(
                ProxyConfig {
                    kind: ProxyKind::Http,
                    address: address.into()
                }
                .proxy()
                .is_err()
            );
        }
        for kind in [ProxyKind::Http, ProxyKind::Socks4, ProxyKind::Socks5] {
            assert!(
                ProxyConfig {
                    kind,
                    address: "localhost:1080".into()
                }
                .proxy()
                .unwrap()
                .is_some()
            );
        }
    }
}
