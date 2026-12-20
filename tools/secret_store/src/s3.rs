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
    /// Parses `s3://bucket/prefix`, taking credentials from the environment
    /// (`AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, optional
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
        Ok(Self {
            bucket: bucket.to_string(),
            prefix: prefix.to_string(),
            region: environment("AWS_REGION")
                .or_else(|| environment("AWS_DEFAULT_REGION"))
                .unwrap_or_else(|| "us-east-1".to_string()),
            endpoint: environment("AWS_ENDPOINT_URL").unwrap_or_default(),
            access_key: environment("AWS_ACCESS_KEY_ID")
                .ok_or_else(|| "AWS_ACCESS_KEY_ID is not set".to_string())?,
            secret_key: environment("AWS_SECRET_ACCESS_KEY")
                .ok_or_else(|| "AWS_SECRET_ACCESS_KEY is not set".to_string())?,
            session_token: environment("AWS_SESSION_TOKEN").unwrap_or_default(),
            agent: ureq::Agent::config_builder()
                .http_status_as_error(false)
                .build()
                .into(),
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

    #[test]
    fn rejects_escaping_keys() {
        let store = store("http://127.0.0.1:1");
        assert!(store.object("../outside").is_err());
        assert!(store.object("/absolute").is_err());
    }
}
