//! Server configuration (JSON file).

use std::fs;
use std::path::Path;

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    #[serde(default = "default_listen")]
    pub listen: String,
    /// SQLite database file.
    #[serde(default = "default_database")]
    pub database: String,
    /// Directory for encrypted secret blobs.
    #[serde(default = "default_storage")]
    pub storage: String,
    /// Public URL, used by dashboards and clients.
    #[serde(default)]
    pub base_url: String,
    /// Trust the first X-Forwarded-For entry as the client address. Enable
    /// only behind a proxy that overwrites the header.
    #[serde(default)]
    pub trust_forwarded_for: bool,
}

fn default_listen() -> String {
    "127.0.0.1:8080".to_string()
}

fn default_database() -> String {
    "secret_store.db".to_string()
}

fn default_storage() -> String {
    "secrets".to_string()
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{} is invalid: {e}", path.display()))
    }
}
