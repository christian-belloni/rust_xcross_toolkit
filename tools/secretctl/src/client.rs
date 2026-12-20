//! HTTP client for the secret store server, and stored credentials.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone)]
pub struct Client {
    pub server: String,
    pub token: String,
    agent: ureq::Agent,
}

impl Client {
    /// A client for `server`. When `SECRETCTL_CA_CERT` names a PEM
    /// certificate, it replaces the system roots, pinning the server to it.
    pub fn new(server: &str, token: &str) -> Result<Self, String> {
        let mut config = ureq::Agent::config_builder()
            // Keep 4xx/5xx responses so their body can be reported.
            .http_status_as_error(false);
        if let Some(path) = std::env::var_os("SECRETCTL_CA_CERT") {
            let path = Path::new(&path);
            let pem = fs::read(path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            let certificate = ureq::tls::Certificate::from_pem(&pem)
                .map_err(|e| format!("{} is not a PEM certificate: {e}", path.display()))?;
            let tls = ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::new_with_certs(&[certificate]))
                .build();
            config = config.tls_config(tls);
        }
        Ok(Self {
            server: server.trim_end_matches('/').to_string(),
            token: token.to_string(),
            agent: config.build().into(),
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.server, path)
    }

    fn finish(
        &self,
        method: &str,
        path: &str,
        mut response: ureq::http::Response<ureq::Body>,
    ) -> Result<Value, String> {
        let status = response.status();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("{method} {path}: {e}"))?;
        if !status.is_success() {
            return Err(format!("{method} {path}: HTTP {}: {}", status.as_u16(), text.trim()));
        }
        if text.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&text).map_err(|e| format!("{method} {path}: invalid response: {e}"))
    }

    fn bearer(&self) -> String {
        format!("Bearer {}", self.token)
    }

    pub fn get(&self, path: &str) -> Result<Value, String> {
        let request = self.agent.get(self.url(path));
        let request = if self.token.is_empty() {
            request
        } else {
            request.header("Authorization", self.bearer())
        };
        let response = request.call().map_err(|e| format!("GET {path}: {e}"))?;
        self.finish("GET", path, response)
    }

    pub fn delete(&self, path: &str) -> Result<Value, String> {
        let request = self.agent.delete(self.url(path));
        let request = if self.token.is_empty() {
            request
        } else {
            request.header("Authorization", self.bearer())
        };
        let response = request.call().map_err(|e| format!("DELETE {path}: {e}"))?;
        self.finish("DELETE", path, response)
    }

    pub fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        let body = serde_json::to_vec(body).map_err(|e| e.to_string())?;
        let request = self
            .agent
            .post(self.url(path))
            .header("Content-Type", "application/json");
        let request = if self.token.is_empty() {
            request
        } else {
            request.header("Authorization", self.bearer())
        };
        let response = request.send(body).map_err(|e| format!("POST {path}: {e}"))?;
        self.finish("POST", path, response)
    }

    pub fn put(&self, path: &str, body: &Value) -> Result<Value, String> {
        let body = serde_json::to_vec(body).map_err(|e| e.to_string())?;
        let request = self
            .agent
            .put(self.url(path))
            .header("Content-Type", "application/json");
        let request = if self.token.is_empty() {
            request
        } else {
            request.header("Authorization", self.bearer())
        };
        let response = request.send(body).map_err(|e| format!("PUT {path}: {e}"))?;
        self.finish("PUT", path, response)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Credentials {
    pub server: String,
    pub token: String,
    pub email: String,
}

impl Credentials {
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| {
            format!("cannot read {} (log in first): {e}", path.display())
        })?;
        serde_json::from_str(&text).map_err(|e| format!("{} is invalid: {e}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        crate::crypto::write_private(path, text.as_bytes())
    }

    pub fn client(&self) -> Result<Client, String> {
        Client::new(&self.server, &self.token)
    }
}
