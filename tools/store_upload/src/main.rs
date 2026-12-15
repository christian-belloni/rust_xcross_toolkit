//! Store upload planning and publishing.
//!
//! `plan` is hermetic: it validates the artifact, hashes it and writes a
//! diffable JSON upload plan. `publish` talks to a store API and is therefore
//! non-hermetic (network + credentials).

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const USAGE: &str = "\
usage:
  store_upload plan --store <play|appstore|windows> --artifact <file> --output <file> [--setting key=value]...
  store_upload publish --plan <file> --credentials <file>
      [--track <track>] [--issuer-id <id>] [--key-id <id>] [--altool <path>]
      [--api-endpoint <url>] [--token-endpoint <url>]";

const STORES: &[&str] = &["play", "appstore", "windows"];

const PLAY_API: &str = "https://androidpublisher.googleapis.com";
const PLAY_SCOPE: &str = "https://www.googleapis.com/auth/androidpublisher";
const APPSTORE_API: &str = "https://api.appstoreconnect.apple.com";
const WINDOWS_API: &str = "https://manage.devcenter.microsoft.com";
const WINDOWS_RESOURCE: &str = "https://manage.devcenter.microsoft.com";

const KINDS: &[(&str, &[&str])] = &[
    ("play", &["aab", "apk"]),
    ("appstore", &["ipa", "pkg"]),
    ("windows", &["msix", "msixbundle"]),
];

const REQUIRED_SETTINGS: &[(&str, &[&str])] = &[
    ("play", &["package_name"]),
    ("appstore", &["bundle_id"]),
    ("windows", &["identity"]),
];

fn artifact_kind(path: &str) -> &'static str {
    if path.ends_with(".aab") {
        "aab"
    } else if path.ends_with(".apk") {
        "apk"
    } else if path.ends_with(".ipa") {
        "ipa"
    } else if path.ends_with(".msixbundle") {
        "msixbundle"
    } else if path.ends_with(".msix") {
        "msix"
    } else if path.ends_with(".pkg") {
        "pkg"
    } else if path.ends_with(".dmg") {
        "dmg"
    } else {
        "unknown"
    }
}

fn sha256(path: &str) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("cannot open {path}: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|e| format!("cannot read {path}: {e}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn allowed(
    store: &str,
    table: &'static [(&'static str, &'static [&'static str])],
) -> Option<&'static [&'static str]> {
    table.iter().find(|(s, _)| *s == store).map(|(_, v)| *v)
}

fn parse_settings(args: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut settings = BTreeMap::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] != "--setting" || i + 1 >= args.len() {
            return Err(format!("unexpected argument: {}", args[i]));
        }
        let pair = &args[i + 1];
        let (key, value) = pair
            .split_once('=')
            .ok_or_else(|| format!("--setting expects key=value, got {pair}"))?;
        settings.insert(key.to_string(), value.to_string());
        i += 2;
    }
    Ok(settings)
}

fn plan(args: &[String]) -> Result<(), String> {
    let mut store = None;
    let mut artifact = None;
    let mut output = None;
    let mut rest = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--store" if i + 1 < args.len() => {
                store = Some(args[i + 1].clone());
                i += 2;
            }
            "--artifact" if i + 1 < args.len() => {
                artifact = Some(args[i + 1].clone());
                i += 2;
            }
            "--output" if i + 1 < args.len() => {
                output = Some(args[i + 1].clone());
                i += 2;
            }
            _ => {
                rest.push(args[i].clone());
                i += 1;
            }
        }
    }

    let store = store.ok_or("--store is required")?;
    let artifact = artifact.ok_or("--artifact is required")?;
    let output = output.ok_or("--output is required")?;

    if !STORES.contains(&store.as_str()) {
        return Err(format!("unknown store {store}; expected one of {STORES:?}"));
    }

    let kind = artifact_kind(&artifact);
    let kinds = allowed(&store, KINDS).unwrap_or(&[]);
    if !kinds.contains(&kind) {
        return Err(format!("{store} accepts {kinds:?}, got {kind} ({artifact})"));
    }

    let settings = parse_settings(&rest)?;
    for required in allowed(&store, REQUIRED_SETTINGS).unwrap_or(&[]) {
        if !settings.contains_key(*required) {
            return Err(format!("{store} requires the '{required}' setting"));
        }
    }

    let size = fs::metadata(&artifact)
        .map_err(|e| format!("cannot stat {artifact}: {e}"))?
        .len();
    let digest = sha256(&artifact)?;

    let plan = json!({
        "store": store,
        "artifact": {
            "kind": kind,
            "path": artifact,
            "sha256": digest,
            "size": size,
        },
        "settings": settings,
    });
    fs::write(&output, serde_json::to_string_pretty(&plan).unwrap() + "\n")
        .map_err(|e| format!("cannot write {output}: {e}"))
}

/// Reads a response body as JSON (or `null` for empty bodies).
macro_rules! call {
    ($expr:expr) => {{
        let mut response = $expr.map_err(|e| format!("request failed: {e}"))?;
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("cannot read response: {e}"))?;
        if text.trim().is_empty() {
            Value::Null
        } else {
            serde_json::from_str::<Value>(&text)
                .map_err(|e| format!("invalid JSON response: {e}: {text}"))?
        }
    }};
}

fn service_account(path: &str) -> Result<(String, String, String), String> {
    let content = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let account: Value =
        serde_json::from_str(&content).map_err(|e| format!("invalid service account JSON: {e}"))?;

    let email = account["client_email"]
        .as_str()
        .ok_or("service account has no client_email")?
        .to_string();
    let key = account["private_key"]
        .as_str()
        .ok_or("service account has no private_key")?
        .to_string();
    let token_uri = account["token_uri"]
        .as_str()
        .unwrap_or("https://oauth2.googleapis.com/token")
        .to_string();

    Ok((email, key, token_uri))
}

fn access_token(email: &str, key: &str, token_uri: &str) -> Result<String, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let claims = json!({
        "iss": email,
        "scope": PLAY_SCOPE,
        "aud": token_uri,
        "iat": now,
        "exp": now + 3600,
    });
    let encoding_key =
        EncodingKey::from_rsa_pem(key.as_bytes()).map_err(|e| format!("invalid private key: {e}"))?;
    let assertion = encode(&Header::new(Algorithm::RS256), &claims, &encoding_key)
        .map_err(|e| format!("cannot sign JWT: {e}"))?;

    let form =
        format!("grant_type=urn:ietf:params:oauth:grant-type:jwt-bearer&assertion={assertion}");
    let body = call!(ureq::post(token_uri)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(form.as_bytes()));

    body["access_token"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("token response has no access_token: {body}"))
}

fn load_plan(path: &str) -> Result<Value, String> {
    serde_json::from_str(
        &fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?,
    )
    .map_err(|e| format!("invalid plan JSON: {e}"))
}

fn play_publish(
    plan: &Value,
    credentials: &str,
    track: &str,
    api_endpoint: &str,
    token_endpoint: &str,
) -> Result<(), String> {
    // Re-verify the artifact before uploading anything.
    let artifact = plan["artifact"]["path"]
        .as_str()
        .ok_or("plan has no artifact path")?;
    let expected = plan["artifact"]["sha256"]
        .as_str()
        .ok_or("plan has no artifact hash")?;
    let actual = sha256(artifact)?;
    if actual != expected {
        return Err(format!("artifact hash mismatch: plan {expected}, actual {actual}"));
    }

    let package_name = plan["settings"]["package_name"]
        .as_str()
        .ok_or("plan has no package_name setting")?;

    let (email, key, token_uri) = service_account(credentials)?;
    let token_uri = if token_endpoint.is_empty() {
        token_uri
    } else {
        token_endpoint.to_string()
    };
    let token = access_token(&email, &key, &token_uri)?;
    let authorization = format!("Bearer {token}");

    let base = format!("{api_endpoint}/androidpublisher/v3/applications/{package_name}");

    let edit = call!(ureq::post(format!("{base}/edits"))
        .header("Authorization", &authorization)
        .send_empty());
    let edit_id = edit["id"]
        .as_str()
        .ok_or_else(|| format!("edit response has no id: {edit}"))?;

    let data = fs::read(artifact).map_err(|e| format!("cannot read {artifact}: {e}"))?;
    let uploaded = call!(ureq::post(format!("{base}/edits/{edit_id}/bundles?uploadType=media"))
        .header("Authorization", &authorization)
        .header("Content-Type", "application/octet-stream")
        .send(data.as_slice()));
    let version_code = uploaded["versionCode"]
        .as_i64()
        .ok_or_else(|| format!("upload response has no versionCode: {uploaded}"))?;

    let release = json!({
        "releases": [{
            "status": "completed",
            "versionCodes": [version_code.to_string()],
        }],
    });
    call!(ureq::put(format!("{base}/edits/{edit_id}/tracks/{track}"))
        .header("Authorization", &authorization)
        .header("Content-Type", "application/json")
        .send(serde_json::to_string(&release).unwrap().as_bytes()));

    call!(ureq::post(format!("{base}/edits/{edit_id}:commit"))
        .header("Authorization", &authorization)
        .send_empty());

    Ok(())
}

fn appstore_jwt(issuer_id: &str, key_id: &str, key: &str) -> Result<String, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let mut header = Header::new(Algorithm::ES256);
    header.kid = Some(key_id.to_string());
    let claims = json!({
        "iss": issuer_id,
        "iat": now,
        "exp": now + 600,
        "aud": "appstoreconnect-v1",
    });
    let encoding_key =
        EncodingKey::from_ec_pem(key.as_bytes()).map_err(|e| format!("invalid EC key: {e}"))?;
    encode(&header, &claims, &encoding_key).map_err(|e| format!("cannot sign JWT: {e}"))
}

fn resolve_altool(override_path: &str) -> Result<String, String> {
    if !override_path.is_empty() {
        return Ok(override_path.to_string());
    }
    let output = Command::new("/usr/bin/xcrun")
        .args(["--find", "altool"])
        .output()
        .map_err(|e| format!("cannot run xcrun (App Store uploads require macOS): {e}"))?;
    if !output.status.success() {
        return Err(
            "xcrun could not find altool (App Store uploads require macOS with Xcode)".to_string(),
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn upload_type(kind: &str) -> &'static str {
    if kind == "pkg" {
        "macos"
    } else {
        "ios"
    }
}

fn appstore_publish(
    plan: &Value,
    credentials: &str,
    issuer_id: &str,
    key_id: &str,
    api_endpoint: &str,
    altool: &str,
) -> Result<(), String> {
    let artifact = plan["artifact"]["path"]
        .as_str()
        .ok_or("plan has no artifact path")?;
    let expected = plan["artifact"]["sha256"]
        .as_str()
        .ok_or("plan has no artifact hash")?;
    let actual = sha256(artifact)?;
    if actual != expected {
        return Err(format!("artifact hash mismatch: plan {expected}, actual {actual}"));
    }

    let bundle_id = plan["settings"]["bundle_id"]
        .as_str()
        .ok_or("plan has no bundle_id setting")?;

    let key = fs::read_to_string(credentials)
        .map_err(|e| format!("cannot read {credentials}: {e}"))?;
    let jwt = appstore_jwt(issuer_id, key_id, &key)?;

    // Validate the credentials and resolve the app before uploading.
    let url = format!("{api_endpoint}/v1/apps?filter[bundleId]={bundle_id}");
    let apps = call!(ureq::get(&url)
        .header("Authorization", format!("Bearer {jwt}"))
        .call());
    let app_id = apps["data"][0]["id"]
        .as_str()
        .ok_or_else(|| format!("no App Store Connect app found for bundle id {bundle_id}: {apps}"))?;

    // altool expects the API key at $HOME/.appstoreconnect/private_keys.
    let altool = resolve_altool(altool)?;
    let home = std::env::temp_dir().join(format!("altool_home_{}", std::process::id()));
    let keys = home.join(".appstoreconnect/private_keys");
    fs::create_dir_all(&keys).map_err(|e| format!("cannot create {}: {e}", keys.display()))?;
    fs::copy(credentials, keys.join(format!("AuthKey_{key_id}.p8")))
        .map_err(|e| format!("cannot stage the API key: {e}"))?;

    let status = Command::new(&altool)
        .args([
            "--upload-app",
            "--type", upload_type(plan["artifact"]["kind"].as_str().unwrap_or("ipa")),
            "--file", artifact,
            "--apiKey", key_id,
            "--apiIssuer", issuer_id,
        ])
        .env("HOME", &home)
        .status()
        .map_err(|e| format!("cannot run {altool}: {e}"))?;
    if !status.success() {
        return Err(format!("altool exited with {status} (app {app_id})"));
    }

    Ok(())
}

fn azure_token(credentials: &Value, token_endpoint: &str) -> Result<String, String> {
    let tenant = credentials["tenant_id"]
        .as_str()
        .ok_or("credentials have no tenant_id")?;
    let client_id = credentials["client_id"]
        .as_str()
        .ok_or("credentials have no client_id")?;
    let client_secret = credentials["client_secret"]
        .as_str()
        .ok_or("credentials have no client_secret")?;

    let endpoint = if token_endpoint.is_empty() {
        format!("https://login.microsoftonline.com/{tenant}/oauth2/v2.0/token")
    } else {
        token_endpoint.to_string()
    };
    let form = format!(
        "grant_type=client_credentials&client_id={client_id}&client_secret={client_secret}&scope={WINDOWS_RESOURCE}/.default"
    );
    let body = call!(ureq::post(&endpoint)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(form.as_bytes()));

    body["access_token"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("token response has no access_token: {body}"))
}

fn windows_publish(
    plan: &Value,
    credentials: &str,
    api_endpoint: &str,
    token_endpoint: &str,
) -> Result<(), String> {
    let artifact = plan["artifact"]["path"]
        .as_str()
        .ok_or("plan has no artifact path")?;
    let expected = plan["artifact"]["sha256"]
        .as_str()
        .ok_or("plan has no artifact hash")?;
    let actual = sha256(artifact)?;
    if actual != expected {
        return Err(format!("artifact hash mismatch: plan {expected}, actual {actual}"));
    }

    let application_id = plan["settings"]["application_id"]
        .as_str()
        .ok_or("plan has no application_id setting")?;

    let credentials_json: Value = serde_json::from_str(
        &fs::read_to_string(credentials)
            .map_err(|e| format!("cannot read {credentials}: {e}"))?,
    )
    .map_err(|e| format!("invalid credentials JSON: {e}"))?;
    let token = azure_token(&credentials_json, token_endpoint)?;
    let authorization = format!("Bearer {token}");

    let base = format!("{api_endpoint}/v1.0/my/applications/{application_id}");

    // 1. Check the application.
    let app = call!(ureq::get(&base)
        .header("Authorization", &authorization)
        .call());
    if app["id"].as_str().is_none() {
        return Err(format!("application not found: {app}"));
    }

    // 2. Create a submission.
    let mut submission = call!(ureq::post(format!("{base}/submissions"))
        .header("Authorization", &authorization)
        .send_empty());
    let submission_id = submission["id"]
        .as_str()
        .ok_or_else(|| format!("submission has no id: {submission}"))?
        .to_string();
    let upload_url = submission["fileUploadUrl"]
        .as_str()
        .ok_or_else(|| format!("submission has no fileUploadUrl: {submission}"))?
        .to_string();

    // 3. Register the package in the submission.
    let name = artifact.replace('\\', "/").rsplit('/').next().unwrap().to_string();
    let mut packages = submission["applicationPackages"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    packages.push(json!({"fileName": name, "fileStatus": "PendingUpload"}));
    submission["applicationPackages"] = json!(packages);

    let submission_url = format!("{base}/submissions/{submission_id}");
    call!(ureq::put(&submission_url)
        .header("Authorization", &authorization)
        .header("Content-Type", "application/json")
        .send(serde_json::to_string(&submission).unwrap().as_bytes()));

    // 4. Upload the package to the submission's SAS URL.
    let data = fs::read(artifact).map_err(|e| format!("cannot read {artifact}: {e}"))?;
    let mut upload = ureq::put(&upload_url)
        .header("x-ms-blob-type", "BlockBlob")
        .header("Content-Type", "application/octet-stream")
        .send(data.as_slice())
        .map_err(|e| format!("upload failed: {e}"))?;
    upload
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("cannot read upload response: {e}"))?;

    // 5. Commit.
    let commit = call!(ureq::post(format!("{submission_url}/commit"))
        .header("Authorization", &authorization)
        .send_empty());
    if commit["status"].as_str() == Some("CommitFailed") {
        return Err(format!("commit failed: {commit}"));
    }

    Ok(())
}

fn publish(args: &[String]) -> Result<(), String> {
    let mut plan_path = None;
    let mut credentials = None;
    let mut track = "internal".to_string();
    let mut api_endpoint = String::new();
    let mut token_endpoint = String::new();
    let mut issuer_id = String::new();
    let mut key_id = String::new();
    let mut altool = String::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--plan" if i + 1 < args.len() => {
                plan_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--credentials" if i + 1 < args.len() => {
                credentials = Some(args[i + 1].clone());
                i += 2;
            }
            "--track" if i + 1 < args.len() => {
                track = args[i + 1].clone();
                i += 2;
            }
            "--api-endpoint" if i + 1 < args.len() => {
                api_endpoint = args[i + 1].clone();
                i += 2;
            }
            "--token-endpoint" if i + 1 < args.len() => {
                token_endpoint = args[i + 1].clone();
                i += 2;
            }
            "--issuer-id" if i + 1 < args.len() => {
                issuer_id = args[i + 1].clone();
                i += 2;
            }
            "--key-id" if i + 1 < args.len() => {
                key_id = args[i + 1].clone();
                i += 2;
            }
            "--altool" if i + 1 < args.len() => {
                altool = args[i + 1].clone();
                i += 2;
            }
            other => return Err(format!("unexpected argument: {other}")),
        }
    }

    let plan = load_plan(&plan_path.ok_or("--plan is required")?)?;
    let credentials = credentials.ok_or("--credentials is required")?;
    let store = plan["store"].as_str().ok_or("plan has no store")?;

    match store {
        "play" => play_publish(
            &plan,
            &credentials,
            &track,
            if api_endpoint.is_empty() { PLAY_API } else { &api_endpoint },
            &token_endpoint,
        ),
        "appstore" => appstore_publish(
            &plan,
            &credentials,
            &issuer_id,
            &key_id,
            if api_endpoint.is_empty() { APPSTORE_API } else { &api_endpoint },
            &altool,
        ),
        "windows" => windows_publish(
            &plan,
            &credentials,
            if api_endpoint.is_empty() { WINDOWS_API } else { &api_endpoint },
            &token_endpoint,
        ),
        other => Err(format!("{other} publishing is not implemented yet")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("plan") => plan(&args[1..]),
        Some("publish") => publish(&args[1..]),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::thread;

    const TEST_KEY: &str = include_str!("../testdata/test_key.pem");

    #[test]
    fn kinds_by_extension() {
        assert_eq!(artifact_kind("x.aab"), "aab");
        assert_eq!(artifact_kind("x.apk"), "apk");
        assert_eq!(artifact_kind("x.ipa"), "ipa");
        assert_eq!(artifact_kind("x.msixbundle"), "msixbundle");
        assert_eq!(artifact_kind("x.msix"), "msix");
        assert_eq!(artifact_kind("x.pkg"), "pkg");
        assert_eq!(artifact_kind("x.dmg"), "dmg");
        assert_eq!(artifact_kind("x.txt"), "unknown");
    }

    #[test]
    fn store_accepts_expected_kinds() {
        assert_eq!(allowed("play", KINDS), Some(&["aab", "apk"][..]));
        assert_eq!(allowed("appstore", KINDS), Some(&["ipa", "pkg"][..]));
        assert_eq!(allowed("nope", KINDS), None);
    }

    #[test]
    fn settings_parse() {
        let settings =
            parse_settings(&["--setting".to_string(), "track=internal".to_string()]).unwrap();
        assert_eq!(settings.get("track").map(String::as_str), Some("internal"));
        assert!(parse_settings(&["nope".to_string()]).is_err());
    }

    fn read_request(stream: &mut TcpStream) -> (String, String, Vec<u8>) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut request_line = String::new();
        reader.read_line(&mut request_line).unwrap();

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
        }

        let mut body = vec![0u8; content_length];
        reader.read_exact(&mut body).unwrap();

        let mut parts = request_line.split_whitespace();
        let method = parts.next().unwrap().to_string();
        let path = parts.next().unwrap().to_string();
        (method, path, body)
    }

    #[test]
    fn play_publish_flow() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let responses = [
                r#"{"access_token":"token"}"#,
                r#"{"id":"edit-1"}"#,
                r#"{"versionCode":42}"#,
                "{}",
                "",
            ];
            let mut requests = Vec::new();
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let (method, path, _) = read_request(&mut stream);
                requests.push(format!("{method} {path}"));
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    response.len(),
                    response,
                )
                .unwrap();
            }
            requests
        });

        let dir = std::env::temp_dir().join(format!("store_upload_test_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();

        let artifact = dir.join("app.aab");
        fs::write(&artifact, b"bundle-bytes").unwrap();
        let digest = sha256(artifact.to_str().unwrap()).unwrap();

        let plan_file = dir.join("plan.json");
        fs::write(
            &plan_file,
            serde_json::to_string(&json!({
                "store": "play",
                "artifact": {
                    "kind": "aab",
                    "path": artifact.to_str().unwrap(),
                    "sha256": digest,
                    "size": 12,
                },
                "settings": {"package_name": "com.example.app"},
            }))
            .unwrap(),
        )
        .unwrap();

        let credentials = dir.join("service_account.json");
        fs::write(
            &credentials,
            serde_json::to_string(&json!({
                "client_email": "test@example.com",
                "private_key": TEST_KEY,
                "token_uri": format!("http://{address}/token"),
            }))
            .unwrap(),
        )
        .unwrap();

        play_publish(
            &load_plan(plan_file.to_str().unwrap()).unwrap(),
            credentials.to_str().unwrap(),
            "internal",
            &format!("http://{address}"),
            "",
        )
        .unwrap();

        let requests = server.join().unwrap();
        assert_eq!(requests[0], "POST /token");
        assert_eq!(
            requests[1],
            "POST /androidpublisher/v3/applications/com.example.app/edits"
        );
        assert!(
            requests[2].starts_with(
                "POST /androidpublisher/v3/applications/com.example.app/edits/edit-1/bundles"
            ),
            "{}",
            requests[2]
        );
        assert_eq!(
            requests[3],
            "PUT /androidpublisher/v3/applications/com.example.app/edits/edit-1/tracks/internal"
        );
        assert_eq!(
            requests[4],
            "POST /androidpublisher/v3/applications/com.example.app/edits/edit-1:commit"
        );
    }

    #[test]
    fn upload_types_by_kind() {
        assert_eq!(upload_type("ipa"), "ios");
        assert_eq!(upload_type("pkg"), "macos");
    }

    #[cfg(unix)]
    #[test]
    fn appstore_publish_flow() {
        use std::os::unix::fs::PermissionsExt;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let (method, path, _) = read_request(&mut stream);
            let response = r#"{"data":[{"id":"app-1","attributes":{"bundleId":"com.example.app"}}]}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response.len(),
                response,
            )
            .unwrap();
            (method, path)
        });

        let dir = std::env::temp_dir().join(format!("store_upload_appstore_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();

        let ipa = dir.join("app.ipa");
        fs::write(&ipa, b"ipa-bytes").unwrap();
        let digest = sha256(ipa.to_str().unwrap()).unwrap();

        let plan_file = dir.join("plan.json");
        fs::write(
            &plan_file,
            serde_json::to_string(&json!({
                "store": "appstore",
                "artifact": {
                    "kind": "ipa",
                    "path": ipa.to_str().unwrap(),
                    "sha256": digest,
                    "size": 9,
                },
                "settings": {"bundle_id": "com.example.app"},
            }))
            .unwrap(),
        )
        .unwrap();

        let key = dir.join("key.p8");
        fs::write(&key, include_str!("../testdata/test_key_ec.pem")).unwrap();

        // Fake altool: checks the staged key and records its arguments.
        let altool = dir.join("fake_altool.sh");
        fs::write(
            &altool,
            "#!/bin/sh\nset -e\ntest -f \"$HOME/.appstoreconnect/private_keys/AuthKey_keyid.p8\"\nprintf '%s\\n' \"$@\" > \"$(dirname \"$0\")/args.txt\"\n",
        )
        .unwrap();
        fs::set_permissions(&altool, fs::Permissions::from_mode(0o755)).unwrap();

        appstore_publish(
            &load_plan(plan_file.to_str().unwrap()).unwrap(),
            key.to_str().unwrap(),
            "issuer-id",
            "keyid",
            &format!("http://{address}"),
            altool.to_str().unwrap(),
        )
        .unwrap();

        let (method, path) = server.join().unwrap();
        assert_eq!(method, "GET");
        assert!(
            path.starts_with("/v1/apps?filter[bundleId]=com.example.app"),
            "{path}"
        );

        let args = fs::read_to_string(dir.join("args.txt")).unwrap();
        assert!(args.contains("--upload-app"), "{args}");
        assert!(args.contains("--apiKey"), "{args}");
        assert!(args.contains("keyid"), "{args}");
        assert!(args.contains("issuer-id"), "{args}");
        assert!(args.contains(ipa.to_str().unwrap()), "{args}");
    }

    #[test]
    fn windows_publish_flow() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let responses = vec![
                r#"{"access_token":"token"}"#.to_string(),
                r#"{"id":"app-1"}"#.to_string(),
                format!(
                    r#"{{"id":"sub-1","fileUploadUrl":"http://{address}/upload","applicationPackages":[]}}"#
                ),
                "{}".to_string(),
                "".to_string(),
                r#"{"status":"CommitStarted"}"#.to_string(),
            ];
            let mut requests = Vec::new();
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let (method, path, body) = read_request(&mut stream);
                requests.push((
                    format!("{method} {path}"),
                    String::from_utf8_lossy(&body).to_string(),
                ));
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    response.len(),
                    response,
                )
                .unwrap();
            }
            requests
        });

        let dir = std::env::temp_dir().join(format!("store_upload_windows_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();

        let artifact = dir.join("app.msix");
        fs::write(&artifact, b"msix-bytes").unwrap();
        let digest = sha256(artifact.to_str().unwrap()).unwrap();

        let plan_file = dir.join("plan.json");
        fs::write(
            &plan_file,
            serde_json::to_string(&json!({
                "store": "windows",
                "artifact": {
                    "kind": "msix",
                    "path": artifact.to_str().unwrap(),
                    "sha256": digest,
                    "size": 10,
                },
                "settings": {
                    "application_id": "app-1",
                    "identity": "com.example.app",
                },
            }))
            .unwrap(),
        )
        .unwrap();

        let credentials = dir.join("azure.json");
        fs::write(
            &credentials,
            serde_json::to_string(&json!({
                "tenant_id": "tenant",
                "client_id": "client",
                "client_secret": "secret",
            }))
            .unwrap(),
        )
        .unwrap();

        windows_publish(
            &load_plan(plan_file.to_str().unwrap()).unwrap(),
            credentials.to_str().unwrap(),
            &format!("http://{address}"),
            &format!("http://{address}/token"),
        )
        .unwrap();

        let requests = server.join().unwrap();
        assert_eq!(requests[0].0, "POST /token");
        assert_eq!(requests[1].0, "GET /v1.0/my/applications/app-1");
        assert_eq!(requests[2].0, "POST /v1.0/my/applications/app-1/submissions");
        assert_eq!(
            requests[3].0,
            "PUT /v1.0/my/applications/app-1/submissions/sub-1"
        );
        assert!(requests[3].1.contains("app.msix"), "{}", requests[3].1);
        assert_eq!(requests[4].0, "PUT /upload");
        assert_eq!(
            requests[5].0,
            "POST /v1.0/my/applications/app-1/submissions/sub-1/commit"
        );
    }
}
