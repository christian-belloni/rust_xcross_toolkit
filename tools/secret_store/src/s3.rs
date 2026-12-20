//! S3 backend for the [`BlobStore`] API (SigV4-signed requests).

use chrono::Utc;
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};

use crate::storage::{BlobStore, check_key};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().into()
}

fn uri_encode_path(path: &str) -> String {
    let mut out = String::new();
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[derive(Default)]
struct Credentials {
    access_key: String,
    secret_key: String,
    session_token: String,
}

/// Percent-encodes a form value.
fn form_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The text between the first `<name>` and `</name>`.
fn xml_tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(&xml[start..end])
}

fn request_text(
    agent: &ureq::Agent,
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> Result<String, String> {
    let response = if method == "GET" {
        let mut request = agent.get(url);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        request.call()
    } else {
        let mut request = if method == "PUT" {
            agent.put(url)
        } else {
            agent.post(url)
        };
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        request.send(body.unwrap_or_default())
    }
    .map_err(|e| format!("{method} {url}: {e}"))?;
    let mut response = response;
    let status = response.status();
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("{method} {url}: {e}"))?;
    if !status.is_success() {
        return Err(format!("{method} {url}: HTTP {}", status.as_u16()));
    }
    Ok(text)
}

fn json_credentials(text: &str, source: &str) -> Result<Credentials, String> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| format!("cannot parse {source} credentials: {e}"))?;
    let field = |name: &str| value[name].as_str().map(str::to_string);
    Ok(Credentials {
        access_key: field("AccessKeyId")
            .ok_or_else(|| format!("{source} credentials have no AccessKeyId"))?,
        secret_key: field("SecretAccessKey")
            .ok_or_else(|| format!("{source} credentials have no SecretAccessKey"))?,
        session_token: field("Token").unwrap_or_default(),
    })
}

/// Credentials from an ECS/EKS container endpoint.
fn container_credentials(
    get: &dyn Fn(&str) -> Option<String>,
    agent: &ureq::Agent,
) -> Result<Option<Credentials>, String> {
    let url = match (
        get("AWS_CONTAINER_CREDENTIALS_RELATIVE_URI"),
        get("AWS_CONTAINER_CREDENTIALS_FULL_URI"),
    ) {
        (Some(relative), _) => Some(format!("http://169.254.170.2{relative}")),
        (_, Some(full)) => Some(full),
        _ => None,
    };
    let Some(url) = url else {
        return Ok(None);
    };
    let authorization = match get("AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE") {
        Some(path) => Some(
            std::fs::read_to_string(&path)
                .map_err(|e| format!("cannot read {path}: {e}"))?
                .trim_end()
                .to_string(),
        ),
        None => get("AWS_CONTAINER_AUTHORIZATION_TOKEN"),
    };
    let mut headers = Vec::new();
    if let Some(authorization) = &authorization {
        headers.push(("Authorization", authorization.as_str()));
    }
    let text = request_text(agent, "GET", &url, &headers, None)?;
    Ok(Some(json_credentials(&text, "container")?))
}

/// Credentials from a Kubernetes web identity role (IRSA) via STS.
fn web_identity_credentials(
    get: &dyn Fn(&str) -> Option<String>,
    agent: &ureq::Agent,
) -> Result<Option<Credentials>, String> {
    let (Some(token_file), Some(role)) = (
        get("AWS_WEB_IDENTITY_TOKEN_FILE"),
        get("AWS_ROLE_ARN"),
    ) else {
        return Ok(None);
    };
    let token = std::fs::read_to_string(&token_file)
        .map_err(|e| format!("cannot read {token_file}: {e}"))?;
    let endpoint = get("AWS_STS_ENDPOINT")
        .unwrap_or_else(|| "https://sts.amazonaws.com".to_string());
    let session = get("AWS_ROLE_SESSION_NAME").unwrap_or_else(|| "secret-store".to_string());
    let body = format!(
        "Action=AssumeRoleWithWebIdentity&Version=2011-06-15&RoleArn={}&RoleSessionName={}&WebIdentityToken={}",
        form_encode(&role),
        form_encode(&session),
        form_encode(token.trim()),
    );
    let text = request_text(
        agent,
        "POST",
        &endpoint,
        &[("Content-Type", "application/x-www-form-urlencoded")],
        Some(body.as_bytes()),
    )?;
    let access_key = xml_tag(&text, "AccessKeyId")
        .ok_or_else(|| "the STS response has no AccessKeyId".to_string())?;
    let secret_key = xml_tag(&text, "SecretAccessKey")
        .ok_or_else(|| "the STS response has no SecretAccessKey".to_string())?;
    Ok(Some(Credentials {
        access_key: access_key.to_string(),
        secret_key: secret_key.to_string(),
        session_token: xml_tag(&text, "SessionToken").unwrap_or_default().to_string(),
    }))
}

/// Credentials from EC2 instance metadata (IMDSv2, falling back to v1).
fn instance_credentials(
    get: &dyn Fn(&str) -> Option<String>,
    agent: &ureq::Agent,
) -> Result<Credentials, String> {
    if get("AWS_EC2_METADATA_DISABLED").is_some_and(|value| value.eq_ignore_ascii_case("true")) {
        return Err("no AWS credentials found (instance metadata is disabled)".to_string());
    }
    let endpoint = get("AWS_EC2_METADATA_SERVICE_ENDPOINT")
        .unwrap_or_else(|| "http://169.254.169.254".to_string());
    let endpoint = endpoint.trim_end_matches('/');
    let token = request_text(
        agent,
        "PUT",
        &format!("{endpoint}/latest/api/token"),
        &[("X-aws-ec2-metadata-token-ttl-seconds", "21600")],
        None,
    )
    .ok();
    let mut headers = Vec::new();
    if let Some(token) = &token {
        headers.push(("X-aws-ec2-metadata-token", token.as_str()));
    }
    let roles = request_text(
        agent,
        "GET",
        &format!("{endpoint}/latest/meta-data/iam/security-credentials/"),
        &headers,
        None,
    )?;
    let role = roles
        .lines()
        .next()
        .filter(|role| !role.is_empty())
        .ok_or_else(|| "instance metadata has no IAM role".to_string())?;
    let text = request_text(
        agent,
        "GET",
        &format!("{endpoint}/latest/meta-data/iam/security-credentials/{role}"),
        &headers,
        None,
    )?;
    json_credentials(&text, "instance")
}

/// Resolves credentials the way the AWS SDKs do, in order: environment,
/// web identity, container endpoint, instance metadata.
fn credentials(
    get: &dyn Fn(&str) -> Option<String>,
    agent: &ureq::Agent,
) -> Result<Credentials, String> {
    if let (Some(access_key), Some(secret_key)) =
        (get("AWS_ACCESS_KEY_ID"), get("AWS_SECRET_ACCESS_KEY"))
    {
        return Ok(Credentials {
            access_key,
            secret_key,
            session_token: get("AWS_SESSION_TOKEN").unwrap_or_default(),
        });
    }
    if let Some(credentials) = web_identity_credentials(get, agent)? {
        return Ok(credentials);
    }
    if let Some(credentials) = container_credentials(get, agent)? {
        return Ok(credentials);
    }
    instance_credentials(get, agent).map_err(|e| {
        format!(
            "{e}; set AWS_ACCESS_KEY_ID/AWS_SECRET_ACCESS_KEY, use a web identity role, a container endpoint or an instance role"
        )
    })
}

pub struct S3Store {
    bucket: String,
    prefix: String,
    region: String,
    endpoint: String,
    access_key: String,
    secret_key: String,
    session_token: String,
    agent: ureq::Agent,
}

impl S3Store {
    /// Parses `s3://bucket/prefix` and resolves credentials from the
    /// environment, a web identity role, a container endpoint or instance
    /// metadata (`AWS_ACCESS_KEY_ID`/`AWS_SECRET_ACCESS_KEY`, optional
    /// `AWS_SESSION_TOKEN`, `AWS_REGION`, `AWS_ENDPOINT_URL`).
    pub fn from_url(url: &str) -> Result<Self, String> {
        let rest = url
            .strip_prefix("s3://")
            .ok_or_else(|| format!("not an s3 url: {url}"))?;
        let (bucket, prefix) = match rest.split_once('/') {
            Some((bucket, prefix)) => (bucket, prefix.trim_matches('/')),
            None => (rest, ""),
        };
        let environment = |name: &str| std::env::var(name).ok();
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(std::time::Duration::from_secs(5)))
            .build()
            .into();
        let credentials = credentials(&environment, &agent)?;
        Ok(Self {
            bucket: bucket.to_string(),
            prefix: prefix.to_string(),
            region: environment("AWS_REGION")
                .or_else(|| environment("AWS_DEFAULT_REGION"))
                .unwrap_or_else(|| "us-east-1".to_string()),
            endpoint: environment("AWS_ENDPOINT_URL").unwrap_or_default(),
            access_key: credentials.access_key,
            secret_key: credentials.secret_key,
            session_token: credentials.session_token,
            agent,
        })
    }

    fn object(&self, key: &str) -> Result<String, String> {
        check_key(key)?;
        Ok(if self.prefix.is_empty() {
            key.to_string()
        } else {
            format!("{}/{}", self.prefix, key)
        })
    }

    /// Returns the request URL and the host used for signing.
    fn url(&self, object: &str) -> (String, String) {
        let encoded = uri_encode_path(object.trim_start_matches('/'));
        if self.endpoint.is_empty() {
            let host = format!("{}.s3.{}.amazonaws.com", self.bucket, self.region);
            (format!("https://{host}/{encoded}"), host)
        } else {
            // Path-style for S3-compatible endpoints (MinIO, tests).
            let endpoint = self.endpoint.trim_end_matches('/');
            let host = endpoint
                .split_once("://")
                .map(|(_, rest)| rest)
                .unwrap_or(endpoint)
                .split('/')
                .next()
                .unwrap_or("")
                .to_string();
            (format!("{endpoint}/{}/{encoded}", self.bucket), host)
        }
    }

    /// AWS signature version 4 for one request.
    fn authorization(
        &self,
        method: &str,
        uri: &str,
        host: &str,
        payload_hash: &str,
    ) -> (String, String, String) {
        let now = Utc::now();
        let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date = now.format("%Y%m%d").to_string();

        let mut canonical_headers = format!(
            "host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\n"
        );
        let mut signed_headers = "host;x-amz-content-sha256;x-amz-date".to_string();
        if !self.session_token.is_empty() {
            canonical_headers.push_str(&format!("x-amz-security-token:{}\n", self.session_token));
            signed_headers.push_str(";x-amz-security-token");
        }

        let signature = self.signature(
            method,
            uri,
            &canonical_headers,
            &signed_headers,
            payload_hash,
            &amz_date,
            &date,
        );
        let scope = format!("{date}/{}/s3/aws4_request", self.region);
        let authorization = format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_headers}, Signature={signature}",
            self.access_key
        );
        (authorization, amz_date, signed_headers)
    }

    /// The SigV4 signature over an already canonicalized request.
    #[allow(clippy::too_many_arguments)]
    fn signature(
        &self,
        method: &str,
        uri: &str,
        canonical_headers: &str,
        signed_headers: &str,
        payload_hash: &str,
        amz_date: &str,
        date: &str,
    ) -> String {
        let canonical_request = format!(
            "{method}\n{uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
        );
        let scope = format!("{date}/{}/s3/aws4_request", self.region);
        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
            hex(&Sha256::digest(canonical_request.as_bytes()))
        );
        let date_key = hmac_sha256(format!("AWS4{}", self.secret_key).as_bytes(), date.as_bytes());
        let region_key = hmac_sha256(&date_key, self.region.as_bytes());
        let service_key = hmac_sha256(&region_key, b"s3");
        let signing_key = hmac_sha256(&service_key, b"aws4_request");
        hex(&hmac_sha256(&signing_key, string_to_sign.as_bytes()))
    }
}

impl BlobStore for S3Store {
    fn put(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        let object = self.object(key)?;
        let (url, host) = self.url(&object);
        let uri = url
            .split_once(&host)
            .map(|(_, rest)| rest.to_string())
            .unwrap_or_default();
        let payload_hash = hex(&Sha256::digest(bytes));
        let (authorization, amz_date, _) = self.authorization("PUT", &uri, &host, &payload_hash);

        let mut request = self
            .agent
            .put(&url)
            .header("Authorization", authorization)
            .header("x-amz-content-sha256", payload_hash)
            .header("x-amz-date", amz_date);
        if !self.session_token.is_empty() {
            request = request.header("x-amz-security-token", &self.session_token);
        }
        let response = request
            .send(bytes.to_vec())
            .map_err(|e| format!("PUT {url}: {e}"))?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!("PUT {url}: HTTP {}", status.as_u16()));
        }
        Ok(())
    }

    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        let object = self.object(key)?;
        let (url, host) = self.url(&object);
        let uri = url
            .split_once(&host)
            .map(|(_, rest)| rest.to_string())
            .unwrap_or_default();
        let payload_hash = hex(&Sha256::digest(b""));
        let (authorization, amz_date, _) = self.authorization("GET", &uri, &host, &payload_hash);

        let mut request = self
            .agent
            .get(&url)
            .header("Authorization", authorization)
            .header("x-amz-content-sha256", payload_hash)
            .header("x-amz-date", amz_date);
        if !self.session_token.is_empty() {
            request = request.header("x-amz-security-token", &self.session_token);
        }
        let mut response = request.call().map_err(|e| format!("GET {url}: {e}"))?;
        let status = response.status();
        if status.as_u16() == 404 {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(format!("GET {url}: HTTP {}", status.as_u16()));
        }
        let bytes = response
            .body_mut()
            .read_to_vec()
            .map_err(|e| format!("GET {url}: {e}"))?;
        Ok(Some(bytes))
    }

    fn delete(&self, key: &str) -> Result<(), String> {
        let object = self.object(key)?;
        let (url, host) = self.url(&object);
        let uri = url
            .split_once(&host)
            .map(|(_, rest)| rest.to_string())
            .unwrap_or_default();
        let payload_hash = hex(&Sha256::digest(b""));
        let (authorization, amz_date, _) = self.authorization("DELETE", &uri, &host, &payload_hash);

        let mut request = self
            .agent
            .delete(&url)
            .header("Authorization", authorization)
            .header("x-amz-content-sha256", payload_hash)
            .header("x-amz-date", amz_date);
        if !self.session_token.is_empty() {
            request = request.header("x-amz-security-token", &self.session_token);
        }
        let response = request.call().map_err(|e| format!("DELETE {url}: {e}"))?;
        let status = response.status();
        if !status.is_success() && status.as_u16() != 404 {
            return Err(format!("DELETE {url}: HTTP {}", status.as_u16()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    use super::*;

    fn read_request(stream: &mut TcpStream) -> (String, String, String, Vec<u8>) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut request_line = String::new();
        reader.read_line(&mut request_line).unwrap();
        let mut headers = String::new();
        let mut content_length = 0usize;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" || line.is_empty() {
                break;
            }
            let lower = line.to_ascii_lowercase();
            if let Some(value) = lower.strip_prefix("content-length:") {
                content_length = value.trim().parse().unwrap();
            }
            headers.push_str(&lower);
        }
        let mut body = vec![0u8; content_length];
        reader.read_exact(&mut body).unwrap();
        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap().to_string();
        let path = parts.next().unwrap().to_string();
        (method, path, headers, body)
    }

    fn serve(responses: Vec<(u16, &'static str)>) -> (String, thread::JoinHandle<Vec<(String, String, String, Vec<u8>)>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let mut requests = Vec::new();
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                requests.push(read_request(&mut stream));
                write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body,
                )
                .unwrap();
            }
            requests
        });
        (format!("http://{address}"), server)
    }

    fn store(endpoint: &str) -> S3Store {
        S3Store {
            bucket: "bucket".to_string(),
            prefix: "prefix".to_string(),
            region: "us-east-1".to_string(),
            endpoint: endpoint.to_string(),
            access_key: "AKID".to_string(),
            secret_key: "SECRET".to_string(),
            session_token: "TOKEN".to_string(),
            agent: ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build()
                .into(),
        }
    }

    #[test]
    fn puts_gets_and_deletes() {
        let (endpoint, server) = serve(vec![(200, ""), (200, "ciphertext"), (204, "")]);
        let store = store(&endpoint);
        assert_eq!(store.put("a/b", b"ciphertext"), Ok(()));
        assert_eq!(store.get("a/b"), Ok(Some(b"ciphertext".to_vec())));
        assert_eq!(store.delete("a/b"), Ok(()));

        let requests = server.join().unwrap();
        assert_eq!(requests[0].0, "PUT");
        assert_eq!(requests[0].1, "/bucket/prefix/a/b");
        assert_eq!(requests[0].3, b"ciphertext");
        assert!(requests[0].2.contains("authorization: aws4-hmac-sha256 credential=akid/"));
        assert!(requests[0].2.contains("x-amz-security-token: token"));
        assert_eq!(requests[1].0, "GET");
        assert_eq!(requests[2].0, "DELETE");
    }

    #[test]
    fn missing_objects_are_none() {
        let (endpoint, server) = serve(vec![(404, "")]);
        let store = store(&endpoint);
        assert_eq!(store.get("missing"), Ok(None));
        server.join().unwrap();
    }

    #[test]
    fn matches_the_aws_sigv4_example() {
        // GET Object example from the S3 SigV4 documentation.
        let mut store = store("http://127.0.0.1:1");
        store.access_key = "AKIAIOSFODNN7EXAMPLE".to_string();
        store.secret_key = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".to_string();
        store.session_token = String::new();
        let payload_hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let headers = format!(
            "host:examplebucket.s3.amazonaws.com\nrange:bytes=0-9\nx-amz-content-sha256:{payload_hash}\nx-amz-date:20130524T000000Z\n"
        );
        let signature = store.signature(
            "GET",
            "/test.txt",
            &headers,
            "host;range;x-amz-content-sha256;x-amz-date",
            payload_hash,
            "20130524T000000Z",
            "20130524",
        );
        assert_eq!(
            signature,
            "f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    fn env(values: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let values: std::collections::HashMap<String, String> = values
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        move |name| values.get(name).cloned()
    }

    fn agent() -> ureq::Agent {
        store("http://127.0.0.1:1").agent
    }

    #[test]
    fn reads_static_credentials() {
        let credentials = credentials(
            &env(&[
                ("AWS_ACCESS_KEY_ID", "AKID"),
                ("AWS_SECRET_ACCESS_KEY", "SECRET"),
                ("AWS_SESSION_TOKEN", "TOKEN"),
            ]),
            &agent(),
        )
        .unwrap();
        assert_eq!(credentials.access_key, "AKID");
        assert_eq!(credentials.secret_key, "SECRET");
        assert_eq!(credentials.session_token, "TOKEN");
    }

    #[test]
    fn assumes_a_web_identity_role() {
        let (endpoint, server) = serve(vec![(
            200,
            "<AssumeRoleWithWebIdentityResponse><Credentials>\
             <AccessKeyId>STSAK</AccessKeyId>\
             <SecretAccessKey>STSSECRET</SecretAccessKey>\
             <SessionToken>STSTOKEN</SessionToken>\
             </Credentials></AssumeRoleWithWebIdentityResponse>",
        )]);
        let token = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(token.path(), "the-token\n").unwrap();
        let credentials = credentials(
            &env(&[
                ("AWS_WEB_IDENTITY_TOKEN_FILE", token.path().to_str().unwrap()),
                ("AWS_ROLE_ARN", "arn:aws:iam::1:role/secret-store"),
                ("AWS_STS_ENDPOINT", &endpoint),
            ]),
            &agent(),
        )
        .unwrap();
        assert_eq!(credentials.access_key, "STSAK");
        assert_eq!(credentials.secret_key, "STSSECRET");
        assert_eq!(credentials.session_token, "STSTOKEN");

        let requests = server.join().unwrap();
        assert_eq!(requests[0].0, "POST");
        let body = String::from_utf8_lossy(&requests[0].3);
        assert!(body.contains("Action=AssumeRoleWithWebIdentity"), "{body}");
        assert!(body.contains("WebIdentityToken=the-token"), "{body}");
    }

    #[test]
    fn reads_container_credentials() {
        let (endpoint, server) = serve(vec![(
            200,
            "{\"AccessKeyId\":\"CAK\",\"SecretAccessKey\":\"CSECRET\",\"Token\":\"CTOKEN\"}",
        )]);
        let credentials = credentials(
            &env(&[
                ("AWS_CONTAINER_CREDENTIALS_FULL_URI", &format!("{endpoint}/creds")),
                ("AWS_CONTAINER_AUTHORIZATION_TOKEN", "the-auth"),
            ]),
            &agent(),
        )
        .unwrap();
        assert_eq!(credentials.access_key, "CAK");
        assert_eq!(credentials.session_token, "CTOKEN");

        let requests = server.join().unwrap();
        assert_eq!(requests[0].1, "/creds");
        assert!(requests[0].2.contains("authorization: the-auth"), "{}", requests[0].2);
    }

    #[test]
    fn reads_instance_credentials_with_imdsv2() {
        let (endpoint, server) = serve(vec![
            (200, "imds-token"),
            (200, "my-role"),
            (200, "{\"AccessKeyId\":\"IAK\",\"SecretAccessKey\":\"ISECRET\",\"Token\":\"ITOKEN\"}"),
        ]);
        let credentials = credentials(
            &env(&[("AWS_EC2_METADATA_SERVICE_ENDPOINT", &endpoint)]),
            &agent(),
        )
        .unwrap();
        assert_eq!(credentials.access_key, "IAK");
        assert_eq!(credentials.secret_key, "ISECRET");

        let requests = server.join().unwrap();
        assert_eq!(requests[0].0, "PUT");
        assert_eq!(requests[0].1, "/latest/api/token");
        assert_eq!(requests[1].1, "/latest/meta-data/iam/security-credentials/");
        assert_eq!(requests[2].1, "/latest/meta-data/iam/security-credentials/my-role");
        assert!(requests[2].2.contains("x-aws-ec2-metadata-token: imds-token"), "{}", requests[2].2);
    }

    #[test]
    fn rejects_escaping_keys() {
        let store = store("http://127.0.0.1:1");
        assert!(store.object("../outside").is_err());
        assert!(store.object("/absolute").is_err());
    }
}
