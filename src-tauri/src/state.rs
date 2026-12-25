use crate::client::MySpotifyClient;

/// Shared by every command. Add caches or settings here.
pub struct AppState {
    pub spotify: MySpotifyClient,
    #[allow(dead_code)] // remove once a command uses it
    pub http: reqwest::Client,
}

impl AppState {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("ssc/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("HTTP client");
        Self {
            spotify: MySpotifyClient,
            http,
        }
    }
}
