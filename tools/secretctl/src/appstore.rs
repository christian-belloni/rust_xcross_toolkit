//! App Store Connect API client for certificates and provisioning profiles.
//!
//! Team keys authenticate with `iss`; individual keys use `sub: user` and no
//! issuer. Certificate/profile *creation* lives in a later phase; this client
//! lists and downloads material.

use std::time::{SystemTime, UNIX_EPOCH};

use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde_json::{json, Value};

const API: &str = "https://api.appstoreconnect.apple.com";

// Apple rejects App Store Connect tokens that live longer than 20 minutes.
const TOKEN_LIFETIME: u64 = 600;

pub fn token_claims(issuer: &str, now: u64) -> Value {
    let mut claims = json!({
        "iat": now,
        "exp": now + TOKEN_LIFETIME,
        "aud": "appstoreconnect-v1",
    });
    if issuer.is_empty() {
        claims["sub"] = json!("user");
    } else {
        claims["iss"] = json!(issuer);
    }
    claims
}

pub fn jwt(issuer: &str, key_id: &str, key: &[u8]) -> Result<String, String> {
    if key_id.is_empty() {
        return Err("--key-id is required".to_string());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let mut header = Header::new(Algorithm::ES256);
    header.kid = Some(key_id.to_string());
    let encoding_key = EncodingKey::from_ec_pem(key).map_err(|e| format!("invalid EC key: {e}"))?;
    encode(&header, &token_claims(issuer, now), &encoding_key)
        .map_err(|e| format!("cannot sign JWT: {e}"))
}

/// Certificate types accepted by the App Store Connect API.
pub const CERTIFICATE_TYPES: &[&str] = &[
    "DEVELOPER_ID_APPLICATION",
    "DEVELOPER_ID_INSTALLER",
    "IOS_DEVELOPMENT",
    "IOS_DISTRIBUTION",
];

/// Profile types accepted by the App Store Connect API, by our kind names.
pub fn profile_type(kind: &str) -> Option<&'static str> {
    match kind {
        "app-store" => Some("IOS_APP_STORE"),
        "development" => Some("IOS_APP_DEVELOPMENT"),
        "ad-hoc" => Some("IOS_APP_ADHOC"),
        _ => None,
    }
}

pub struct Api {
    agent: ureq::Agent,
    base: String,
    token: String,
}

impl Api {
    pub fn new(issuer: &str, key_id: &str, key: &[u8]) -> Result<Self, String> {
        Ok(Self {
            agent: ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build()
                .into(),
            base: API.to_string(),
            token: jwt(issuer, key_id, key)?,
        })
    }

    /// Overrides the API endpoint (tests).
    pub fn with_endpoint(mut self, base: &str) -> Self {
        self.base = base.trim_end_matches('/').to_string();
        self
    }

    fn get(&self, path: &str) -> Result<Value, String> {
        let mut response = self
            .agent
            .get(format!("{}{}", self.base, path))
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Accept", "application/json")
            .call()
            .map_err(|e| format!("GET {path}: {e}"))?;
        let status = response.status();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("GET {path}: {e}"))?;
        if !status.is_success() {
            return Err(format!("GET {path}: HTTP {}: {}", status.as_u16(), text.trim()));
        }
        serde_json::from_str(&text).map_err(|e| format!("GET {path}: invalid response: {e}"))
    }

    /// Lists certificates of a type: `[{"id", "name"}]`.
    pub fn certificates(&self, certificate_type: &str) -> Result<Vec<Value>, String> {
        let value = self.get(&format!(
            "/v1/certificates?filter%5BcertificateType%5D={certificate_type}&limit=200"
        ))?;
        Ok(value["data"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|item| {
                json!({
                    "id": item["id"],
                    "name": item["attributes"]["name"],
                    "expiration": item["attributes"]["expirationDate"],
                })
            })
            .collect())
    }

    /// The base64 DER content of a certificate.
    pub fn certificate_content(&self, id: &str) -> Result<String, String> {
        let value = self.get(&format!("/v1/certificates/{id}"))?;
        value["data"]["attributes"]["certificateContent"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("certificate {id} has no content"))
    }

    /// Lists profiles for a bundle id and kind: `[{"id", "name"}]`.
    pub fn profiles(&self, bundle_id: &str, kind: &str) -> Result<Vec<Value>, String> {
        let profile_type =
            profile_type(kind).ok_or_else(|| format!("unknown profile kind: {kind}"))?;
        let value = self.get(&format!(
            "/v1/profiles?filter%5BprofileType%5D={profile_type}&filter%5Bname%5D={bundle_id}&limit=200"
        ))?;
        Ok(value["data"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|item| {
                json!({
                    "id": item["id"],
                    "name": item["attributes"]["name"],
                    "expiration": item["attributes"]["expirationDate"],
                })
            })
            .collect())
    }

    /// The base64 profile content.
    pub fn profile_content(&self, id: &str) -> Result<String, String> {
        let value = self.get(&format!("/v1/profiles/{id}"))?;
        value["data"]["attributes"]["profileContent"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("profile {id} has no content"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn individual_keys_use_subject_team_keys_use_issuer() {
        let individual = token_claims("", 100);
        assert_eq!(individual["sub"], "user");
        assert!(individual.get("iss").is_none());

        let team = token_claims("issuer-id", 100);
        assert_eq!(team["iss"], "issuer-id");
        assert!(team.get("sub").is_none());
        assert_eq!(team["exp"], 100 + TOKEN_LIFETIME);
    }

    #[test]
    fn maps_profile_kinds() {
        assert_eq!(profile_type("app-store"), Some("IOS_APP_STORE"));
        assert_eq!(profile_type("development"), Some("IOS_APP_DEVELOPMENT"));
        assert_eq!(profile_type("ad-hoc"), Some("IOS_APP_ADHOC"));
        assert_eq!(profile_type("other"), None);
    }
}
