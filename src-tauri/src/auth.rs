use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub audio_url: String,
}

pub struct ApiClientState {
    pub token: RwLock<Option<String>>,
    pub http: reqwest::Client,
    pub base_url: String,
}

impl ApiClientState {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            token: RwLock::new(None),
            http: reqwest::Client::new(),
            base_url: base_url.into(),
        }
    }

    pub async fn set_token(&self, token: String) {
        let mut guard = self.token.write().await;
        *guard = Some(token.trim().to_string());
    }

    pub async fn fetch_tracks(&self) -> Result<Vec<Track>, String> {
        let token = {
            let guard = self.token.read().await;
            guard
                .clone()
                .ok_or_else(|| "Missing auth token. Set token first.".to_string())?
        };

        let url = format!("{}/tracks", self.base_url.trim_end_matches('/'));
        let resp = self
            .http
            .get(&url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| format!("Request failed: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("API returned status {}", resp.status()));
        }

        resp.json::<Vec<Track>>()
            .await
            .map_err(|e| format!("Failed to parse tracks: {e}"))
    }
}
