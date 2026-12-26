//! App Store Connect API client for certificates and provisioning profiles.
//!
//! Team keys authenticate with `iss`; individual keys use `sub: user` and no
//! issuer. This client lists, downloads and creates Apple signing material.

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
    "DEVELOPER_ID_APPLICATION_G2",
    "DEVELOPER_ID_INSTALLER",
    "IOS_DEVELOPMENT",
    "IOS_DISTRIBUTION",
    "MAC_APP_DISTRIBUTION",
    "MAC_APP_DEVELOPMENT",
];

/// Profile types accepted by the App Store Connect API, by our kind names.
pub fn profile_type(kind: &str) -> Option<&'static str> {
    match kind {
        "app-store" => Some("IOS_APP_STORE"),
        "development" => Some("IOS_APP_DEVELOPMENT"),
        "ad-hoc" => Some("IOS_APP_ADHOC"),
        "mac-app-store" => Some("MAC_APP_STORE"),
        "mac-development" => Some("MAC_APP_DEVELOPMENT"),
        "mac-direct" => Some("MAC_APP_DIRECT"),
        _ => None,
    }
}

/// Certificate types that can sign a profile of `kind`, most preferred first.
pub fn profile_certificate_types(kind: &str) -> &'static [&'static str] {
    match kind {
        "app-store" => &["IOS_DISTRIBUTION"],
        "development" => &["IOS_DEVELOPMENT"],
        "ad-hoc" => &["IOS_DISTRIBUTION"],
        "mac-app-store" => &["MAC_APP_DISTRIBUTION"],
        "mac-development" => &["MAC_APP_DEVELOPMENT"],
        "mac-direct" => &["DEVELOPER_ID_APPLICATION", "DEVELOPER_ID_APPLICATION_G2"],
        _ => &[],
    }
}

/// Whether a profile of `kind` is restricted to registered devices.
pub fn profile_needs_devices(kind: &str) -> bool {
    matches!(kind, "development" | "ad-hoc" | "mac-development")
}

/// The App Store Connect platform for bundle ids and devices of `kind`.
pub fn profile_platform(kind: &str) -> &'static str {
    if kind.starts_with("mac-") {
        "MAC_OS"
    } else {
        "IOS"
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
            agent: crate::tls::agent("ASC_CA_CERT", "ASC_TLS_ROOTS")?,
            base: API.to_string(),
            token: jwt(issuer, key_id, key)?,
        })
    }

    /// Overrides the API endpoint (tests).
    pub fn with_endpoint(mut self, base: &str) -> Self {
        self.base = base.trim_end_matches('/').to_string();
        self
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
            return Err(format!(
                "{method} {path}: HTTP {}: {}",
                status.as_u16(),
                text.trim()
            ));
        }
        serde_json::from_str(&text).map_err(|e| format!("{method} {path}: invalid response: {e}"))
    }

    fn get(&self, path: &str) -> Result<Value, String> {
        let response = self
            .agent
            .get(format!("{}{}", self.base, path))
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Accept", "application/json")
            .call()
            .map_err(|e| format!("GET {path}: {e}"))?;
        self.finish("GET", path, response)
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value, String> {
        let body = serde_json::to_vec(body).map_err(|e| e.to_string())?;
        let response = self
            .agent
            .post(format!("{}{}", self.base, path))
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Accept", "application/json")
            .header("Content-Type", "application/json")
            .send(body)
            .map_err(|e| format!("POST {path}: {e}"))?;
        self.finish("POST", path, response)
    }

    /// Creates a certificate from a base64 DER certificate signing request.
    /// Returns the base64 DER certificate content.
    pub fn create_certificate(
        &self,
        certificate_type: &str,
        csr_content: &str,
    ) -> Result<String, String> {
        let value = self.post(
            "/v1/certificates",
            &json!({
                "data": {
                    "type": "certificates",
                    "attributes": {
                        "certificateType": certificate_type,
                        "csrContent": csr_content,
                    },
                },
            }),
        )?;
        if let Some(content) = value["data"]["attributes"]["certificateContent"].as_str() {
            return Ok(content.to_string());
        }
        let id = value["data"]["id"]
            .as_str()
            .ok_or_else(|| "the created certificate has no id".to_string())?;
        self.certificate_content(id)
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
        let Some(bundle) = self.bundle_id(bundle_id)? else {
            return Ok(Vec::new());
        };
        let value = self.get(&format!(
            "/v1/bundleIds/{bundle}/profiles?filter%5BprofileType%5D={profile_type}&limit=200"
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

    /// The id of a bundle id resource, if it exists.
    pub fn bundle_id(&self, identifier: &str) -> Result<Option<String>, String> {
        let value = self.get(&format!(
            "/v1/bundleIds?filter%5Bidentifier%5D={}",
            encode_query(identifier)
        ))?;
        Ok(value["data"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(|item| item["id"].as_str())
            .map(str::to_string))
    }

    /// The id of a bundle id resource, creating it when it is missing.
    pub fn ensure_bundle_id(&self, identifier: &str, platform: &str) -> Result<String, String> {
        if let Some(id) = self.bundle_id(identifier)? {
            return Ok(id);
        }
        let created = self.post(
            "/v1/bundleIds",
            &json!({
                "data": {
                    "type": "bundleIds",
                    "attributes": {
                        "identifier": identifier,
                        "name": identifier,
                        "platform": platform,
                    },
                },
            }),
        )?;
        created["data"]["id"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| "the created bundle id has no id".to_string())
    }

    /// The id of a device, registering it when it is missing.
    pub fn ensure_device(&self, udid: &str, platform: &str) -> Result<String, String> {
        let value = self.get(&format!("/v1/devices?filter%5Budid%5D={}", encode_query(udid)))?;
        if let Some(id) = value["data"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(|item| item["id"].as_str())
        {
            return Ok(id.to_string());
        }
        let created = self.post(
            "/v1/devices",
            &json!({
                "data": {
                    "type": "devices",
                    "attributes": {
                        "name": udid,
                        "platform": platform,
                        "udid": udid,
                    },
                },
            }),
        )?;
        created["data"]["id"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| format!("the registered device {udid} has no id"))
    }

    /// Every device registered for `platform` (`IOS` or `MAC_OS`), following
    /// pagination.
    pub fn devices(&self, platform: &str) -> Result<Vec<String>, String> {
        let mut ids = Vec::new();
        let mut path = format!(
            "/v1/devices?filter%5Bplatform%5D={}&limit=200",
            encode_query(platform)
        );
        loop {
            let value = self.get(&path)?;
            for item in value["data"].as_array().into_iter().flatten() {
                if let Some(id) = item["id"].as_str() {
                    ids.push(id.to_string());
                }
            }
            match value["links"]["next"].as_str() {
                Some(next) if !next.is_empty() => {
                    let next_path = next
                        .strip_prefix(&self.base)
                        .or_else(|| next.strip_prefix(API))
                        .ok_or_else(|| format!("unexpected pagination link: {next}"))?;
                    path = next_path.to_string();
                }
                _ => break,
            }
        }
        Ok(ids)
    }

    /// Creates a profile and returns its base64 content.
    #[allow(clippy::too_many_arguments)]
    pub fn create_profile(
        &self,
        name: &str,
        profile_type: &str,
        bundle_id: &str,
        certificate_ids: &[String],
        device_ids: &[String],
    ) -> Result<String, String> {
        let certificates: Vec<Value> = certificate_ids
            .iter()
            .map(|id| json!({ "type": "certificates", "id": id }))
            .collect();
        let devices: Vec<Value> = device_ids
            .iter()
            .map(|id| json!({ "type": "devices", "id": id }))
            .collect();
        let mut relationships = json!({
            "bundleId": { "data": { "type": "bundleIds", "id": bundle_id } },
            "certificates": { "data": certificates },
        });
        if !devices.is_empty() {
            relationships["devices"] = json!({ "data": devices });
        }
        let value = self.post(
            "/v1/profiles",
            &json!({
                "data": {
                    "type": "profiles",
                    "attributes": {
                        "name": name,
                        "profileType": profile_type,
                    },
                    "relationships": relationships,
                },
            }),
        )?;
        if let Some(content) = value["data"]["attributes"]["profileContent"].as_str() {
            return Ok(content.to_string());
        }
        let id = value["data"]["id"]
            .as_str()
            .ok_or_else(|| "the created profile has no id".to_string())?;
        self.profile_content(id)
    }
}

/// Percent-encodes a query value.
fn encode_query(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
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
    fn encodes_query_values() {
        assert_eq!(encode_query("com.example.app-1_2~3"), "com.example.app-1_2~3");
        assert_eq!(encode_query("a b&c=d"), "a%20b%26c%3Dd");
    }

    #[test]
    fn maps_profile_kinds() {
        assert_eq!(profile_type("app-store"), Some("IOS_APP_STORE"));
        assert_eq!(profile_type("development"), Some("IOS_APP_DEVELOPMENT"));
        assert_eq!(profile_type("ad-hoc"), Some("IOS_APP_ADHOC"));
        assert_eq!(profile_type("mac-app-store"), Some("MAC_APP_STORE"));
        assert_eq!(profile_type("mac-development"), Some("MAC_APP_DEVELOPMENT"));
        assert_eq!(profile_type("mac-direct"), Some("MAC_APP_DIRECT"));
        assert_eq!(profile_type("other"), None);
    }

    fn fake_server(responses: Vec<&'static str>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        use std::io::{BufRead, BufReader, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let mut paths = Vec::new();
            for body in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                reader.read_line(&mut request).unwrap();
                paths.push(request.split_whitespace().nth(1).unwrap_or("").to_string());
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                }
                let body = body.replace("__BASE__", &format!("http://{address}"));
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                )
                .unwrap();
            }
            paths
        });
        (format!("http://{address}"), handle)
    }

    #[test]
    fn lists_devices_across_pages() {
        let (endpoint, server) = fake_server(vec![
            "{\"data\":[{\"id\":\"d1\"},{\"id\":\"d2\"}],\"links\":{\"next\":\"__BASE__/v1/devices?cursor=2\"}}",
            "{\"data\":[{\"id\":\"d3\"}],\"links\":{\"next\":null}}",
        ]);
        let api = Api {
            agent: ureq::Agent::config_builder().http_status_as_error(false).build().into(),
            base: endpoint,
            token: "token".to_string(),
        };
        assert_eq!(api.devices("MAC_OS").unwrap(), vec!["d1", "d2", "d3"]);
        let paths = server.join().unwrap();
        assert_eq!(paths.len(), 2);
        assert!(paths[0].contains("filter%5Bplatform%5D=MAC_OS"), "{:?}", paths);
        assert_eq!(paths[1], "/v1/devices?cursor=2");
    }

    #[test]
    fn macos_profiles_use_mac_certificates_and_platforms() {
        assert_eq!(profile_certificate_types("app-store"), &["IOS_DISTRIBUTION"]);
        assert_eq!(profile_certificate_types("mac-app-store"), &["MAC_APP_DISTRIBUTION"]);
        assert_eq!(profile_certificate_types("mac-development"), &["MAC_APP_DEVELOPMENT"]);
        assert_eq!(
            profile_certificate_types("mac-direct"),
            &["DEVELOPER_ID_APPLICATION", "DEVELOPER_ID_APPLICATION_G2"]
        );
        assert!(profile_needs_devices("development"));
        assert!(profile_needs_devices("ad-hoc"));
        assert!(profile_needs_devices("mac-development"));
        assert!(!profile_needs_devices("app-store"));
        assert!(!profile_needs_devices("mac-app-store"));
        assert!(!profile_needs_devices("mac-direct"));
        assert_eq!(profile_platform("app-store"), "IOS");
        assert_eq!(profile_platform("mac-app-store"), "MAC_OS");
    }
}
