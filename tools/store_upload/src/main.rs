//! Store upload planning and publishing.
//!
//! `plan` is hermetic: it validates the artifact, hashes it and writes a
//! diffable JSON upload plan. `publish` talks to a store API and is therefore
//! non-hermetic (network + credentials).

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::process::{Command, ExitCode};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

const USAGE: &str = "\
usage:
  store_upload plan --store <play|appstore|windows> --artifact <file> --output <file> [--setting key=value]...
  store_upload publish --plan <file> --credentials <file>
      [--track <track>] [--issuer-id <id>] [--key-id <id>] [--altool <path>]
      [--api-endpoint <url>] [--token-endpoint <url>]
  store_upload status --store <play|appstore|windows> --output <file> [--artifact <file>]
      [--identity <id>] [--manifest <file>] [--entitlements <file>]
      [--credentials <file>] [--api-endpoint <url>] [--token-endpoint <url>]
  store_upload token --key <p8> --key-id <id> [--issuer <id>]
  store_upload summary --input <report.json>";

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
    ("play", &[]),
    ("appstore", &["bundle_id"]),
    ("windows", &["identity"]),
];

// Binary Android manifest (AXML) chunk types.
const AXML_FILE: u16 = 0x0003;
const AXML_STRING_POOL: u16 = 0x0001;
const AXML_START_ELEMENT: u16 = 0x0102;
const AXML_TYPE_STRING: u8 = 0x03;
const AXML_NO_INDEX: u32 = 0xFFFFFFFF;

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

fn u16_at(data: &[u8], offset: usize) -> Result<u16, String> {
    data.get(offset..offset + 2)
        .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
        .ok_or_else(|| "truncated Android manifest".to_string())
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32, String> {
    data.get(offset..offset + 4)
        .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
        .ok_or_else(|| "truncated Android manifest".to_string())
}

fn string_pool(data: &[u8], chunk: usize) -> Result<Vec<String>, String> {
    let count = u32_at(data, chunk + 8)? as usize;
    let flags = u32_at(data, chunk + 16)?;
    let strings_start = chunk + u32_at(data, chunk + 20)? as usize;
    let utf8 = flags & 0x100 != 0;
    let offsets = chunk + 28;

    let mut strings = Vec::with_capacity(count);
    for index in 0..count {
        let mut position = strings_start + u32_at(data, offsets + index * 4)? as usize;
        if utf8 {
            let mut length = data[position] as usize;
            position += 1;
            if length & 0x80 != 0 {
                length = ((length & 0x7F) << 8) | data[position] as usize;
                position += 1;
            }
            let bytes = data
                .get(position..position + length)
                .ok_or_else(|| "truncated Android manifest string".to_string())?;
            strings.push(String::from_utf8_lossy(bytes).to_string());
        } else {
            let mut length = u16_at(data, position)? as usize;
            position += 2;
            if length & 0x8000 != 0 {
                length = ((length & 0x7FFF) << 16) | u16_at(data, position)? as usize;
                position += 2;
            }
            let mut units = Vec::with_capacity(length);
            for _ in 0..length {
                units.push(u16_at(data, position)?);
                position += 2;
            }
            strings.push(String::from_utf16_lossy(&units));
        }
    }
    Ok(strings)
}

/// Returns the `package` attribute of the `<manifest>` element.
fn android_package_name(manifest: &[u8]) -> Result<String, String> {
    if u16_at(manifest, 0)? != AXML_FILE {
        return Err("not a binary Android manifest".to_string());
    }

    let mut strings = Vec::new();
    let mut offset = 8;
    while offset + 8 <= manifest.len() {
        let chunk_type = u16_at(manifest, offset)?;
        let header_size = u16_at(manifest, offset + 2)? as usize;
        let size = u32_at(manifest, offset + 4)? as usize;
        if size == 0 {
            break;
        }

        if chunk_type == AXML_STRING_POOL {
            strings = string_pool(manifest, offset)?;
        } else if chunk_type == AXML_START_ELEMENT {
            let element = offset + header_size;
            let name = strings.get(u32_at(manifest, element + 4)? as usize);
            let attribute_start = u16_at(manifest, element + 8)? as usize;
            let attribute_size = u16_at(manifest, element + 10)? as usize;
            let attribute_count = u16_at(manifest, element + 12)? as usize;

            if name.map(String::as_str) == Some("manifest") {
                let attributes = element + attribute_start;
                for index in 0..attribute_count {
                    let attribute = attributes + index * attribute_size;
                    if strings.get(u32_at(manifest, attribute + 4)? as usize).map(String::as_str)
                        != Some("package")
                    {
                        continue;
                    }

                    let raw = u32_at(manifest, attribute + 8)?;
                    if raw != AXML_NO_INDEX {
                        return strings
                            .get(raw as usize)
                            .cloned()
                            .ok_or_else(|| "invalid package string".to_string());
                    }
                    let data_type = manifest.get(attribute + 15).copied().unwrap_or(0);
                    let data = u32_at(manifest, attribute + 16)?;
                    if data_type != AXML_TYPE_STRING {
                        return Err("manifest package is not a string".to_string());
                    }
                    return strings
                        .get(data as usize)
                        .cloned()
                        .ok_or_else(|| "invalid package string".to_string());
                }
            }
        }

        offset += size;
    }

    Err("manifest has no package attribute".to_string())
}

fn proto_varint(data: &[u8], offset: usize) -> Result<(u64, usize), String> {
    let mut value = 0u64;
    let mut shift = 0;
    let mut position = offset;
    loop {
        let byte = *data
            .get(position)
            .ok_or_else(|| "truncated protobuf".to_string())?;
        position += 1;
        value |= ((byte & 0x7F) as u64) << shift;
        if byte & 0x80 == 0 {
            return Ok((value, position));
        }
        shift += 7;
        if shift > 63 {
            return Err("invalid protobuf varint".to_string());
        }
    }
}

/// Returns the length-delimited fields of a protobuf message.
fn proto_fields(data: &[u8]) -> Result<Vec<(u64, &[u8])>, String> {
    let mut fields = Vec::new();
    let mut offset = 0;
    while offset < data.len() {
        let (key, next) = proto_varint(data, offset)?;
        offset = next;
        let field = key >> 3;
        match key & 7 {
            0 => {
                let (_, next) = proto_varint(data, offset)?;
                offset = next;
            }
            1 => offset += 8,
            2 => {
                let (length, next) = proto_varint(data, offset)?;
                offset = next;
                let end = offset + length as usize;
                fields.push((field, data.get(offset..end).ok_or("truncated protobuf")?));
                offset = end;
            }
            5 => offset += 4,
            _ => return Err("unsupported protobuf wire type".to_string()),
        }
    }
    Ok(fields)
}

fn proto_string(data: &[u8], wanted: u64) -> Result<Option<String>, String> {
    for (field, payload) in proto_fields(data)? {
        if field == wanted {
            return Ok(Some(String::from_utf8_lossy(payload).to_string()));
        }
    }
    Ok(None)
}

/// Returns the `package` attribute of a proto-XML `<manifest>` (AAB).
fn proto_package_name(manifest: &[u8]) -> Result<String, String> {
    // XmlNode.element (1) -> XmlElement.name (3) / attribute (4)
    // XmlAttribute.name (2) / value (3)
    let element = proto_fields(manifest)?
        .into_iter()
        .find(|(field, _)| *field == 1)
        .map(|(_, payload)| payload)
        .ok_or_else(|| "manifest has no element".to_string())?;

    if proto_string(element, 3)?.as_deref() != Some("manifest") {
        return Err("manifest root element is not <manifest>".to_string());
    }

    for (field, payload) in proto_fields(element)? {
        if field != 4 {
            continue;
        }
        if proto_string(payload, 2)?.as_deref() == Some("package") {
            return proto_string(payload, 3)?
                .ok_or_else(|| "manifest package attribute has no value".to_string());
        }
    }

    Err("manifest has no package attribute".to_string())
}

/// Reads the application id from an APK or AAB.
fn android_package_name_from(path: &str) -> Result<String, String> {
    let file = fs::File::open(path).map_err(|e| format!("cannot open {path}: {e}"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("{path} is not a zip archive: {e}"))?;

    // AABs store the manifest as proto XML.
    if let Ok(mut entry) = archive.by_name("base/manifest/AndroidManifest.xml") {
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|e| format!("cannot read the manifest: {e}"))?;
        return proto_package_name(&bytes);
    }

    // APKs store the manifest as binary XML.
    if let Ok(mut entry) = archive.by_name("AndroidManifest.xml") {
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|e| format!("cannot read the manifest: {e}"))?;
        return android_package_name(&bytes);
    }

    Err(format!("no AndroidManifest.xml found in {path}"))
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

    let mut settings = parse_settings(&rest)?;
    for required in allowed(&store, REQUIRED_SETTINGS).unwrap_or(&[]) {
        if !settings.contains_key(*required) {
            return Err(format!("{store} requires the '{required}' setting"));
        }
    }

    if store == "play" {
        // The application id lives in the artifact's manifest.
        let actual = android_package_name_from(&artifact)?;
        match settings.get("package_name") {
            Some(provided) if provided != &actual => {
                return Err(format!(
                    "package_name '{provided}' does not match the artifact's '{actual}'"
                ));
            }
            Some(_) => {}
            None => {
                settings.insert("package_name".to_string(), actual);
            }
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
fn http() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            // Keep 4xx/5xx responses so their body can be reported.
            .http_status_as_error(false)
            .build()
            .into()
    })
}

macro_rules! call {
    ($expr:expr) => {
        call!($expr, "")
    };
    ($expr:expr, $context:expr) => {{
        let context = $context;
        let mut response = $expr.map_err(|e| format!("{context}request failed: {e}"))?;
        let status = response.status();
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("{context}cannot read response: {e}"))?;
        if !status.is_success() {
            // The server date vs. the local clock diagnoses JWT time rejections.
            let server_date = response
                .headers()
                .get("date")
                .and_then(|value| value.to_str().ok())
                .unwrap_or("-");
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|elapsed| elapsed.as_secs())
                .unwrap_or(0);
            return Err(format!(
                "{context}request failed: http status: {} (server date: {server_date}, local epoch: {now}): {}",
                status.as_u16(),
                text.trim(),
            ));
        }
        if text.trim().is_empty() {
            Value::Null
        } else {
            serde_json::from_str::<Value>(&text)
                .map_err(|e| format!("{context}invalid JSON response: {e}: {text}"))?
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
    let body = call!(http().post(token_uri)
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

    let edit = call!(http().post(format!("{base}/edits"))
        .header("Authorization", &authorization)
        .send_empty());
    let edit_id = edit["id"]
        .as_str()
        .ok_or_else(|| format!("edit response has no id: {edit}"))?;

    let data = fs::read(artifact).map_err(|e| format!("cannot read {artifact}: {e}"))?;
    let uploaded = call!(http().post(format!("{base}/edits/{edit_id}/bundles?uploadType=media"))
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
    call!(http().put(format!("{base}/edits/{edit_id}/tracks/{track}"))
        .header("Authorization", &authorization)
        .header("Content-Type", "application/json")
        .send(serde_json::to_string(&release).unwrap().as_bytes()));

    call!(http().post(format!("{base}/edits/{edit_id}:commit"))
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
    let mut claims = json!({
        "iat": now,
        "exp": now + 600,
        "aud": "appstoreconnect-v1",
    });

    // Team keys identify themselves with `iss`; individual keys use
    // `sub: "user"` instead and must not set `iss`.
    if issuer_id.is_empty() {
        claims["sub"] = json!("user");
    } else {
        claims["iss"] = json!(issuer_id);
    }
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
    let apps = call!(http().get(&url)
        .header("Authorization", format!("Bearer {jwt}"))
        .call());
    let app_id = apps["data"][0]["id"]
        .as_str()
        .ok_or_else(|| format!("no App Store Connect app found for bundle id {bundle_id}: {apps}"))?;

    // altool expects the API key at $HOME/.appstoreconnect/private_keys. Use a
    // unique private home and remove it afterwards: the key is a credential.
    let altool = resolve_altool(altool)?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    let home = std::env::temp_dir().join(format!("altool_home_{}_{nonce}", std::process::id()));
    let configuration = home.join(".appstoreconnect");
    let keys = configuration.join("private_keys");
    fs::create_dir_all(&keys).map_err(|e| format!("cannot create {}: {e}", keys.display()))?;
    let key = keys.join(format!("AuthKey_{key_id}.p8"));
    fs::copy(credentials, &key).map_err(|e| format!("cannot stage the API key: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for directory in [&home, &configuration, &keys] {
            fs::set_permissions(directory, fs::Permissions::from_mode(0o700))
                .map_err(|e| format!("cannot restrict {}: {e}", directory.display()))?;
        }
        fs::set_permissions(&key, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("cannot restrict {}: {e}", key.display()))?;
    }

    let status = Command::new(&altool)
        .args([
            "--upload-app",
            "--type", upload_type(plan["artifact"]["kind"].as_str().unwrap_or("ipa")),
            "--file", artifact,
            "--apiKey", key_id,
            "--apiIssuer", issuer_id,
        ])
        .env("HOME", &home)
        .status();
    let _ = fs::remove_dir_all(&home);
    let status = status.map_err(|e| format!("cannot run {altool}: {e}"))?;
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
    let body = call!(http().post(&endpoint)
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
    let app = call!(http().get(&base)
        .header("Authorization", &authorization)
        .call());
    if app["id"].as_str().is_none() {
        return Err(format!("application not found: {app}"));
    }

    // 2. Create a submission.
    let mut submission = call!(http().post(format!("{base}/submissions"))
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
    call!(http().put(&submission_url)
        .header("Authorization", &authorization)
        .header("Content-Type", "application/json")
        .send(serde_json::to_string(&submission).unwrap().as_bytes()));

    // 4. Upload the package to the submission's SAS URL.
    let data = fs::read(artifact).map_err(|e| format!("cannot read {artifact}: {e}"))?;
    let mut upload = http().put(&upload_url)
        .header("x-ms-blob-type", "BlockBlob")
        .header("Content-Type", "application/octet-stream")
        .send(data.as_slice())
        .map_err(|e| format!("upload failed: {e}"))?;
    upload
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("cannot read upload response: {e}"))?;

    // 5. Commit.
    let commit = call!(http().post(format!("{submission_url}/commit"))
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

fn summary_lines(report: &Value) -> Vec<String> {
    let text = |key: &str| report[key].as_str().unwrap_or("-").to_string();
    let mut lines = vec![
        format!("store:    {}", text("store")),
        format!("identity: {}", text("identity")),
        format!(
            "artifact: {} ({})",
            report["artifact"]["kind"].as_str().unwrap_or("-"),
            report["artifact"]["sha256"].as_str().unwrap_or("-"),
        ),
    ];

    for (key, label) in [
        ("latest_build", "build"),
        ("latest_review", "review"),
        ("latest_release", "release"),
    ] {
        let value = &report[key];
        let rendered = if value.is_null() {
            "none".to_string()
        } else {
            let id = value["id"].as_str().unwrap_or("-");
            match value["train"].as_str() {
                Some(train) if !train.is_empty() => format!("{id} ({train})"),
                _ => id.to_string(),
            }
        };
        lines.push(format!("{:<8} {}", format!("{label}:"), rendered));
    }

    lines.push("compatibility:".to_string());
    let empty = Vec::new();
    for entry in report["compatibility"].as_array().unwrap_or(&empty) {
        let than = |key: &str| {
            entry[key]
                .as_array()
                .map(|values| {
                    values
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .unwrap_or_default()
        };
        lines.push(format!(
            "  {:<20} {} declared=[{}] store=[{}]",
            entry["name"].as_str().unwrap_or("-"),
            if entry["ok"].as_bool().unwrap_or(false) {
                "ok"
            } else {
                "MISMATCH"
            },
            than("declared"),
            than("store"),
        ));
    }

    if let Some(error) = report["compatibility_error"].as_str() {
        lines.push(format!("compatibility error: {error}"));
    }
    lines
}

fn latest_version_code(bundles: &Value) -> Option<i64> {
    bundles["bundles"]
        .as_array()?
        .iter()
        .filter_map(|bundle| bundle["versionCode"].as_i64())
        .max()
}

fn latest_track_releases(tracks: &Value) -> (Value, Value) {
    let mut review: Option<(i64, Value)> = None;
    let mut release: Option<(i64, Value)> = None;

    let empty = Vec::new();
    for track in tracks["tracks"].as_array().unwrap_or(&empty) {
        for entry in track["releases"].as_array().unwrap_or(&empty) {
            let code = entry["versionCodes"]
                .as_array()
                .unwrap_or(&empty)
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|value| value.parse::<i64>().ok())
                .max()
                .unwrap_or(0);
            let status = entry["status"].as_str().unwrap_or("");
            let value = json!({"id": code.to_string(), "status": status});

            let newer = |current: &Option<(i64, Value)>| current.as_ref().map(|(c, _)| code > *c).unwrap_or(true);
            match status {
                "halted" | "inProgress" => {
                    if newer(&review) {
                        review = Some((code, value));
                    }
                }
                "completed" => {
                    if newer(&release) {
                        release = Some((code, value));
                    }
                }
                _ => {}
            }
        }
    }

    (
        review.map(|(_, value)| value).unwrap_or(Value::Null),
        release.map(|(_, value)| value).unwrap_or(Value::Null),
    )
}

fn play_status(
    package_name: &str,
    credentials: &str,
    api_endpoint: &str,
    token_endpoint: &str,
) -> Result<(Value, Value, Value), String> {
    let (email, key, token_uri) = service_account(credentials)?;
    let token_uri = if token_endpoint.is_empty() {
        token_uri
    } else {
        token_endpoint.to_string()
    };
    let token = access_token(&email, &key, &token_uri)?;
    let authorization = format!("Bearer {token}");
    let base = format!("{api_endpoint}/androidpublisher/v3/applications/{package_name}");

    let bundles = call!(http().get(format!("{base}/bundles"))
        .header("Authorization", &authorization)
        .call());
    let build = latest_version_code(&bundles)
        .map(|code| json!({"id": code.to_string()}))
        .unwrap_or(Value::Null);

    let tracks = call!(http().get(format!("{base}/tracks"))
        .header("Authorization", &authorization)
        .call());
    let (review, release) = latest_track_releases(&tracks);

    Ok((build, review, release))
}

fn value_or_env(value: &str, env: &str) -> Result<String, String> {
    if env.is_empty() {
        Ok(value.to_string())
    } else {
        std::env::var(env).map_err(|_| format!("environment variable {env} is not set"))
    }
}

fn version_key(value: &str) -> Vec<i64> {
    value
        .split('.')
        .map(|part| part.parse::<i64>().unwrap_or(0))
        .collect()
}

fn latest_appstore_versions(versions: &Value) -> (Value, Value) {
    let mut review: Option<(Vec<i64>, Value)> = None;
    let mut release: Option<(Vec<i64>, Value)> = None;

    let empty = Vec::new();
    for version in versions["data"].as_array().unwrap_or(&empty) {
        let attributes = &version["attributes"];
        let string = attributes["versionString"].as_str().unwrap_or("");
        let state = attributes["appStoreState"].as_str().unwrap_or("");
        let key = version_key(string);
        let value = json!({"id": string, "status": state});

        let newer = |current: &Option<(Vec<i64>, Value)>| {
            current.as_ref().map(|(k, _)| key > *k).unwrap_or(true)
        };
        match state {
            "IN_REVIEW" | "WAITING_FOR_REVIEW" => {
                if newer(&review) {
                    review = Some((key, value));
                }
            }
            "READY_FOR_SALE" => {
                if newer(&release) {
                    release = Some((key, value));
                }
            }
            _ => {}
        }
    }

    (
        review.map(|(_, value)| value).unwrap_or(Value::Null),
        release.map(|(_, value)| value).unwrap_or(Value::Null),
    )
}

fn latest_appstore_build(builds: &Value) -> Value {
    let empty = Vec::new();
    let items = builds["data"].as_array().unwrap_or(&empty);
    if items.is_empty() {
        return Value::Null;
    }
    let attributes = &items[0]["attributes"];

    // The release train (marketing version) comes from the included
    // preReleaseVersion resource.
    let train = builds["included"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .find(|item| item["type"] == "preReleaseVersions")
        .and_then(|item| item["attributes"]["version"].as_str())
        .unwrap_or("");

    json!({
        "id": attributes["version"].as_str().unwrap_or("-"),
        "train": train,
        "uploaded": attributes["uploadedDate"].as_str().unwrap_or(""),
    })
}

fn appstore_status(
    bundle_id: &str,
    credentials: &str,
    issuer_id: &str,
    key_id: &str,
    api_endpoint: &str,
) -> Result<(Value, Value, Value), String> {
    let key = fs::read_to_string(credentials)
        .map_err(|e| format!("cannot read {credentials}: {e}"))?;
    let authorization = format!("Bearer {}", appstore_jwt(issuer_id, key_id, &key)?);

    let apps = call!(
        http().get(format!("{api_endpoint}/v1/apps?filter[bundleId]={bundle_id}"))
            .header("Authorization", &authorization)
            .call(),
        "querying apps: "
    );
    let app_id = apps["data"][0]["id"]
        .as_str()
        .ok_or_else(|| format!("no App Store Connect app for bundle id {bundle_id}: {apps}"))?;

    let versions = call!(http().get(format!("{api_endpoint}/v1/apps/{app_id}/appStoreVersions?limit=200"))
        .header("Authorization", &authorization)
        .call());
    let (review, release) = latest_appstore_versions(&versions);

    let builds = call!(http().get(format!(
        "{api_endpoint}/v1/builds?filter[app]={app_id}&sort=-uploadedDate&limit=1&include=preReleaseVersion"
    ))
    .header("Authorization", &authorization)
    .call());

    Ok((latest_appstore_build(&builds), review, release))
}

fn microsoft_submissions(submissions: &Value) -> Vec<Value> {
    if let Some(items) = submissions["value"].as_array() {
        items.clone()
    } else if let Some(items) = submissions.as_array() {
        items.clone()
    } else {
        Vec::new()
    }
}

fn microsoft_latest(submissions: &Value) -> (Value, Value, Value) {
    let mut build = Value::Null;
    let mut review: Option<Value> = None;
    let mut release: Option<Value> = None;

    for item in microsoft_submissions(submissions) {
        let status = item["status"].as_str().unwrap_or("");
        let date = item["createdDate"]
            .as_str()
            .or(item["publishedDate"].as_str())
            .unwrap_or("");
        let entry = json!({
            "id": item["id"].as_str().unwrap_or(""),
            "status": status,
        });

        if build.is_null() {
            if let Some(file) = item["applicationPackages"]
                .as_array()
                .and_then(|packages| packages.first())
                .and_then(|package| package["fileName"].as_str())
            {
                build = json!({"id": file, "uploaded": date});
            }
        }

        match status {
            "Certification" | "Certified" | "CommitStarted" => {
                if review.is_none() {
                    review = Some(entry);
                }
            }
            "Published" | "Release" => {
                if release.is_none() {
                    release = Some(entry);
                }
            }
            _ => {}
        }
    }

    (
        build,
        review.unwrap_or(Value::Null),
        release.unwrap_or(Value::Null),
    )
}

fn microsoft_status(
    application_id: &str,
    credentials: &str,
    api_endpoint: &str,
    token_endpoint: &str,
) -> Result<(Value, Value, Value), String> {
    let credentials_json: Value = serde_json::from_str(
        &fs::read_to_string(credentials)
            .map_err(|e| format!("cannot read {credentials}: {e}"))?,
    )
    .map_err(|e| format!("invalid credentials JSON: {e}"))?;
    let token = azure_token(&credentials_json, token_endpoint)?;

    let submissions = call!(http().get(format!(
        "{api_endpoint}/v1.0/my/applications/{application_id}/submissions"
    ))
    .header("Authorization", format!("Bearer {token}"))
    .call());

    Ok(microsoft_latest(&submissions))
}

fn plist_keys(data: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(data);
    let mut keys = Vec::new();
    let mut rest = text.as_ref();
    while let Some(start) = rest.find("<key>") {
        rest = &rest[start + 5..];
        match rest.find("</key>") {
            Some(end) => {
                keys.push(rest[..end].to_string());
                rest = &rest[end..];
            }
            None => break,
        }
    }
    keys
}

fn manifest_package(manifest: &str) -> Option<String> {
    let start = manifest.find("<manifest")?;
    let element = &manifest[start..];
    let end = element.find('>')?;
    let element = &element[..end];
    let index = element.find("package=")?;
    let rest = &element[index + "package=".len()..];
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let rest = &rest[1..];
    let end = rest.find(quote)?;
    Some(rest[..end].to_string())
}

fn android_package_name_from_manifest(path: &str) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    manifest_package(&text).ok_or_else(|| format!("no package attribute in {path}"))
}

fn entitlement_keys(profile: &[u8]) -> Vec<String> {
    plist_keys(profile)
        .into_iter()
        .filter(|key| key.starts_with("com.apple.") || key == "aps-environment")
        .collect()
}

fn entitlement_capabilities(keys: &[String]) -> Vec<String> {
    let mut capabilities = Vec::new();
    for key in keys {
        let capability = if key == "com.apple.security.application-groups" {
            "APP_GROUPS"
        } else if key == "aps-environment" {
            "PUSH_NOTIFICATIONS"
        } else if key.starts_with("com.apple.developer.icloud") {
            "ICLOUD"
        } else if key == "com.apple.developer.associated-domains" {
            "ASSOCIATED_DOMAINS"
        } else if key == "com.apple.developer.healthkit" {
            "HEALTHKIT"
        } else if key == "com.apple.developer.homekit" {
            "HOMEKIT"
        } else if key == "com.apple.developer.in-app-payments" {
            "APPLE_PAY"
        } else if key == "com.apple.developer.siri" {
            "SIRI"
        } else {
            continue
        };
        if !capabilities.contains(&capability.to_string()) {
            capabilities.push(capability.to_string());
        }
    }
    capabilities
}

fn compatibility_entries(declared: &[String], configured: &[String]) -> Vec<Value> {
    declared
        .iter()
        .map(|name| {
            let enabled = configured.contains(name);
            json!({
                "name": name,
                "declared": [name],
                "store": if enabled { vec![name.clone()] } else { Vec::<String>::new() },
                "ok": enabled,
            })
        })
        .collect()
}

fn msix_capabilities(manifest: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(manifest);
    let mut names = Vec::new();
    for marker in [
        "<Capability Name=\"",
        "<rescap:Capability Name=\"",
        "<DeviceCapability Name=\"",
    ] {
        let mut rest = text.as_ref();
        while let Some(start) = rest.find(marker) {
            rest = &rest[start + marker.len()..];
            if let Some(end) = rest.find('"') {
                let name = rest[..end].to_string();
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    names
}

fn zip_entry<F>(path: &str, predicate: F) -> Result<Option<Vec<u8>>, String>
where
    F: Fn(&str) -> bool,
{
    let file = fs::File::open(path).map_err(|e| format!("cannot open {path}: {e}"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("{path} is not a zip archive: {e}"))?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|e| e.to_string())?;
        let name = entry.name().map_err(|e| e.to_string())?;
        if !predicate(name.as_ref()) {
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        return Ok(Some(bytes));
    }
    Ok(None)
}

fn appstore_capabilities(
    bundle_id: &str,
    credentials: &str,
    issuer_id: &str,
    key_id: &str,
    api_endpoint: &str,
) -> Result<Vec<String>, String> {
    let key = fs::read_to_string(credentials)
        .map_err(|e| format!("cannot read {credentials}: {e}"))?;
    let authorization = format!("Bearer {}", appstore_jwt(issuer_id, key_id, &key)?);

    let ids = call!(
        http().get(format!(
            "{api_endpoint}/v1/bundleIds?filter[identifier]={bundle_id}"
        ))
            .header("Authorization", &authorization)
            .call(),
        "querying bundle capabilities: "
    );
    let resource = ids["data"][0]["id"]
        .as_str()
        .ok_or_else(|| format!("no bundle id {bundle_id}: {ids}"))?;

    let capabilities = call!(
        http().get(format!(
            "{api_endpoint}/v1/bundleIds/{resource}/bundleIdCapabilities"
        ))
            .header("Authorization", &authorization)
            .call(),
        "querying bundle capabilities: "
    );

    let empty = Vec::new();
    let mut names = Vec::new();
    for item in capabilities["data"].as_array().unwrap_or(&empty) {
        if let Some(name) = item["attributes"]["capabilityType"].as_str() {
            names.push(name.to_string());
        }
    }
    Ok(names)
}

fn status(args: &[String]) -> Result<(), String> {
    let mut store = None;
    let mut artifact = None;
    let mut identity = String::new();
    let mut output = None;
    let mut credentials = String::new();
    let mut api_endpoint = String::new();
    let mut token_endpoint = String::new();
    let mut issuer_id = String::new();
    let mut issuer_env = String::new();
    let mut key_id = String::new();
    let mut key_id_env = String::new();
    let mut application_id = String::new();
    let mut entitlements = String::new();
    let mut manifest = String::new();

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
            "--identity" if i + 1 < args.len() => {
                identity = args[i + 1].clone();
                i += 2;
            }
            "--output" if i + 1 < args.len() => {
                output = Some(args[i + 1].clone());
                i += 2;
            }
            "--credentials" if i + 1 < args.len() => {
                credentials = args[i + 1].clone();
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
            "--issuer-env" if i + 1 < args.len() => {
                issuer_env = args[i + 1].clone();
                i += 2;
            }
            "--key-id" if i + 1 < args.len() => {
                key_id = args[i + 1].clone();
                i += 2;
            }
            "--key-id-env" if i + 1 < args.len() => {
                key_id_env = args[i + 1].clone();
                i += 2;
            }
            "--application-id" if i + 1 < args.len() => {
                application_id = args[i + 1].clone();
                i += 2;
            }
            "--entitlements" if i + 1 < args.len() => {
                entitlements = args[i + 1].clone();
                i += 2;
            }
            "--manifest" if i + 1 < args.len() => {
                manifest = args[i + 1].clone();
                i += 2;
            }
            other => return Err(format!("unexpected argument: {other}")),
        }
    }

    let store = store.ok_or("--store is required")?;
    let output = output.ok_or("--output is required")?;

    if !STORES.contains(&store.as_str()) {
        return Err(format!("unknown store {store}; expected one of {STORES:?}"));
    }

    // The merged Android manifest carries the final application id.
    if identity.is_empty() && !manifest.is_empty() {
        identity = android_package_name_from_manifest(&manifest)?;
    }

    // The artifact is optional: without it the report only carries metadata
    // (identity, application id), which is all the store APIs need.
    let mut artifact_report = Value::Null;
    if let Some(artifact) = &artifact {
        let kind = artifact_kind(artifact);
        let accepted = allowed(&store, KINDS).unwrap_or(&[]);
        if !accepted.contains(&kind) {
            return Err(format!("{store} accepts {accepted:?}, got {kind} ({artifact})"));
        }

        if identity.is_empty() && store == "play" {
            identity = android_package_name_from(artifact)?;
        }

        let size = fs::metadata(artifact)
            .map_err(|e| format!("cannot stat {artifact}: {e}"))?
            .len();
        let digest = sha256(artifact)?;

        artifact_report = json!({
            "kind": kind,
            "path": artifact,
            "sha256": digest,
            "size": size,
        });
    }

    let mut latest_build = Value::Null;
    let mut latest_review = Value::Null;
    let mut latest_release = Value::Null;
    let mut compatibility = Vec::new();
    let mut compatibility_error = String::new();
    if store == "play" && !credentials.is_empty() {
        if identity.is_empty() {
            return Err("cannot query the Play Store without an application id".to_string());
        }
        let (build, review, release) = play_status(
            &identity,
            &credentials,
            if api_endpoint.is_empty() { PLAY_API } else { &api_endpoint },
            &token_endpoint,
        )?;
        latest_build = build;
        latest_review = review;
        latest_release = release;
    }

    if store == "windows" && !credentials.is_empty() {
        if application_id.is_empty() {
            return Err("cannot query the Microsoft Store without an application id".to_string());
        }
        let (build, review, release) = microsoft_status(
            &application_id,
            &credentials,
            if api_endpoint.is_empty() { WINDOWS_API } else { &api_endpoint },
            &token_endpoint,
        )?;
        latest_build = build;
        latest_review = review;
        latest_release = release;
    }

    if store == "appstore" && !credentials.is_empty() {
        if identity.is_empty() {
            return Err("cannot query the App Store without a bundle id".to_string());
        }
        let issuer = value_or_env(&issuer_id, &issuer_env)?;
        let key_id_value = value_or_env(&key_id, &key_id_env)?;
        let endpoint = if api_endpoint.is_empty() {
            APPSTORE_API
        } else {
            &api_endpoint
        };

        let (build, review, release) =
            appstore_status(&identity, &credentials, &issuer, &key_id_value, endpoint)?;
        latest_build = build;
        latest_review = review;
        latest_release = release;

        // Prefer the entitlements file; fall back to the profile in the IPA.
        let declared_entitlements = if !entitlements.is_empty() {
            Some(
                fs::read(&entitlements)
                    .map_err(|e| format!("cannot read {entitlements}: {e}"))?,
            )
        } else {
            match &artifact {
                Some(artifact) => zip_entry(artifact, |name| {
                    name.starts_with("Payload/") && name.ends_with("embedded.mobileprovision")
                })?,
                None => None,
            }
        };
        if let Some(profile) = declared_entitlements {
            let declared = entitlement_capabilities(&entitlement_keys(&profile));
            match appstore_capabilities(&identity, &credentials, &issuer, &key_id_value, endpoint) {
                Ok(configured) => compatibility = compatibility_entries(&declared, &configured),
                // The status itself succeeded, so a failure here means the key
                // cannot query the capability endpoints (individual API keys
                // are not allowed to use provisioning endpoints). Report it
                // instead of failing the whole status.
                Err(error) => compatibility_error = error,
            }
        }
    }

    let report = json!({
        "store": store,
        "identity": identity,
        "artifact": artifact_report,
        "latest_build": latest_build,
        "latest_review": latest_review,
        "latest_release": latest_release,
        "compatibility": compatibility,
        "compatibility_error": if compatibility_error.is_empty() {
            Value::Null
        } else {
            json!(compatibility_error)
        },
    });
    fs::write(&output, serde_json::to_string_pretty(&report).unwrap() + "\n")
        .map_err(|e| format!("cannot write {output}: {e}"))
}

fn summary(args: &[String]) -> Result<(), String> {
    if args.len() != 2 || args[0] != "--input" {
        return Err("usage: summary --input <report.json>".to_string());
    }
    let report: Value = serde_json::from_str(
        &fs::read_to_string(&args[1]).map_err(|e| format!("cannot read {}: {e}", args[1]))?,
    )
    .map_err(|e| format!("invalid report JSON: {e}"))?;

    for line in summary_lines(&report) {
        println!("{line}");
    }
    Ok(())
}

fn token(args: &[String]) -> Result<(), String> {
    let mut key = String::new();
    let mut key_id = String::new();
    let mut issuer_id = String::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--key" if i + 1 < args.len() => {
                key = args[i + 1].clone();
                i += 2;
            }
            "--key-id" if i + 1 < args.len() => {
                key_id = args[i + 1].clone();
                i += 2;
            }
            "--issuer" if i + 1 < args.len() => {
                issuer_id = args[i + 1].clone();
                i += 2;
            }
            other => return Err(format!("unexpected argument: {other}")),
        }
    }

    if key.is_empty() || key_id.is_empty() {
        return Err("token requires --key and --key-id".to_string());
    }
    let pem = fs::read_to_string(&key).map_err(|e| format!("cannot read {key}: {e}"))?;
    println!("{}", appstore_jwt(&issuer_id, &key_id, &pem)?);
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("plan") => plan(&args[1..]),
        Some("publish") => publish(&args[1..]),
        Some("status") => status(&args[1..]),
        Some("token") => token(&args[1..]),
        Some("summary") => summary(&args[1..]),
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

    #[test]
    fn android_package_from_manifest() {
        // Proto manifest from an AAB.
        let manifest = include_bytes!("../testdata/AndroidManifest.xml");
        assert_eq!(
            proto_package_name(manifest).unwrap(),
            "com.example.helloworld"
        );

        // Binary manifest from an APK.
        let manifest = include_bytes!("../testdata/AndroidManifest.apk.xml");
        assert_eq!(
            android_package_name(manifest).unwrap(),
            "com.example.helloworld"
        );
    }

    #[test]
    fn android_package_rejects_garbage() {
        assert!(android_package_name(b"not a manifest").is_err());
        assert!(proto_package_name(b"not a manifest").is_err());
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
    fn summary_renders() {
        let report = json!({
            "store": "play",
            "identity": "com.example.app",
            "artifact": {"kind": "aab", "path": "a.aab", "sha256": "abc", "size": 1},
            "latest_build": {"id": "42"},
            "latest_review": Value::Null,
            "latest_release": Value::Null,
            "compatibility": [
                {"name": "app_groups", "declared": ["g"], "store": ["g"], "ok": true},
            ],
        });
        let lines = summary_lines(&report);
        assert!(lines.iter().any(|line| line.contains("com.example.app")));
        assert!(lines.iter().any(|line| line.contains("42")));
        assert!(lines.iter().any(|line| line.contains("app_groups") && line.contains("ok")));
    }

    #[test]
    fn play_status_flow() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let responses = vec![
                r#"{"access_token":"token"}"#.to_string(),
                r#"{"bundles":[{"versionCode":41},{"versionCode":42}]}"#.to_string(),
                r#"{"tracks":[
                    {"track":"internal","releases":[{"versionCodes":["42"],"status":"inProgress"}]},
                    {"track":"production","releases":[{"versionCodes":["40"],"status":"completed"}]}
                ]}"#
                .to_string(),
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

        let dir = std::env::temp_dir().join(format!("store_upload_play_status_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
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

        let (build, review, release) = play_status(
            "com.example.app",
            credentials.to_str().unwrap(),
            &format!("http://{address}"),
            "",
        )
        .unwrap();

        assert_eq!(build, json!({"id": "42"}));
        assert_eq!(review, json!({"id": "42", "status": "inProgress"}));
        assert_eq!(release, json!({"id": "40", "status": "completed"}));

        let requests = server.join().unwrap();
        assert_eq!(requests[0], "POST /token");
        assert_eq!(requests[1], "GET /androidpublisher/v3/applications/com.example.app/bundles");
        assert_eq!(requests[2], "GET /androidpublisher/v3/applications/com.example.app/tracks");
    }

    fn b64url_decode(input: &str) -> Vec<u8> {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = Vec::new();
        let mut buffer: u32 = 0;
        let mut bits = 0;
        for byte in input.bytes().filter(|b| *b != b'=') {
            let value = ALPHABET.iter().position(|c| *c == byte).unwrap() as u32;
            buffer = (buffer << 6) | value;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((buffer >> bits) as u8);
            }
        }
        out
    }

    #[test]
    fn appstore_jwt_omits_an_empty_issuer() {
        let key = include_str!("../testdata/test_key_ec.pem");
        let claims = |jwt: String| -> Value {
            let payload = jwt.split('.').nth(1).unwrap();
            serde_json::from_slice(&b64url_decode(payload)).unwrap()
        };

        let team = claims(appstore_jwt("issuer-id", "key-id", key).unwrap());
        assert_eq!(team["iss"], "issuer-id");
        assert!(team.get("sub").is_none());

        let individual = claims(appstore_jwt("", "key-id", key).unwrap());
        assert_eq!(individual["sub"], "user");
        assert!(individual.get("iss").is_none());
    }

    #[test]
    fn status_without_an_artifact() {
        let dir = std::env::temp_dir().join(format!("store_upload_status_meta_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let manifest = dir.join("AndroidManifest.xml");
        fs::write(
            &manifest,
            r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="com.example.app"><application /></manifest>"#,
        )
        .unwrap();
        let out = dir.join("status.json");

        status(&[
            "--store".to_string(),
            "play".to_string(),
            "--manifest".to_string(),
            manifest.to_str().unwrap().to_string(),
            "--output".to_string(),
            out.to_str().unwrap().to_string(),
        ])
        .unwrap();

        let report: Value = serde_json::from_str(&fs::read_to_string(&out).unwrap()).unwrap();
        assert_eq!(report["identity"], "com.example.app");
        assert!(report["artifact"].is_null());
    }

    #[test]
    fn manifest_package_attribute() {
        let manifest = r#"<?xml version="1.0"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="com.example.app">
    <application android:name=".App" />
</manifest>"#;
        assert_eq!(manifest_package(manifest), Some("com.example.app".to_string()));
        assert_eq!(manifest_package("<manifest><application /></manifest>"), None);
    }

    #[test]
    fn appstore_status_flow() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let responses = vec![
                r#"{"data":[{"id":"app-1"}]}"#.to_string(),
                r#"{"data":[
                    {"id":"v2","attributes":{"versionString":"1.2.0","appStoreState":"IN_REVIEW"}},
                    {"id":"v1","attributes":{"versionString":"1.1.0","appStoreState":"READY_FOR_SALE"}}
                ]}"#
                .to_string(),
                r#"{"data":[{"id":"b1","attributes":{"version":"43","uploadedDate":"2026-12-17"}}],
                    "included":[{"type":"preReleaseVersions","id":"p1","attributes":{"version":"1.2.0"}}]}"#
                    .to_string(),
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

        let dir = std::env::temp_dir().join(format!("store_upload_appstore_status_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let key = dir.join("key.p8");
        fs::write(&key, include_str!("../testdata/test_key_ec.pem")).unwrap();

        let (build, review, release) = appstore_status(
            "com.example.app",
            key.to_str().unwrap(),
            "issuer-id",
            "key-id",
            &format!("http://{address}"),
        )
        .unwrap();

        assert_eq!(build, json!({"id": "43", "train": "1.2.0", "uploaded": "2026-12-17"}));
        assert_eq!(review, json!({"id": "1.2.0", "status": "IN_REVIEW"}));
        assert_eq!(release, json!({"id": "1.1.0", "status": "READY_FOR_SALE"}));

        let requests = server.join().unwrap();
        assert_eq!(requests[0], "GET /v1/apps?filter[bundleId]=com.example.app");
        assert_eq!(requests[1], "GET /v1/apps/app-1/appStoreVersions?limit=200");
        assert_eq!(
            requests[2],
            "GET /v1/builds?filter[app]=app-1&sort=-uploadedDate&limit=1&include=preReleaseVersion",
        );
    }

    #[test]
    fn version_keys_compare_numerically() {
        assert!(version_key("1.10.0") > version_key("1.9.0"));
        assert_eq!(version_key("2"), vec![2]);
    }

    #[test]
    fn microsoft_status_flow() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let responses = vec![
                r#"{"access_token":"token"}"#.to_string(),
                r#"{"value":[
                    {"id":"sub-3","status":"Certification","createdDate":"2026-12-16","applicationPackages":[{"fileName":"app_3.msix"}]},
                    {"id":"sub-2","status":"Release","createdDate":"2026-12-10","applicationPackages":[{"fileName":"app_2.msix"}]},
                    {"id":"sub-1","status":"Release","createdDate":"2026-12-01","applicationPackages":[{"fileName":"app_1.msix"}]}
                ]}"#
                .to_string(),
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

        let dir = std::env::temp_dir().join(format!("store_upload_ms_status_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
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

        let (build, review, release) = microsoft_status(
            "app-1",
            credentials.to_str().unwrap(),
            &format!("http://{address}"),
            &format!("http://{address}/token"),
        )
        .unwrap();

        assert_eq!(build, json!({"id": "app_3.msix", "uploaded": "2026-12-16"}));
        assert_eq!(review, json!({"id": "sub-3", "status": "Certification"}));
        assert_eq!(release, json!({"id": "sub-2", "status": "Release"}));

        let requests = server.join().unwrap();
        assert_eq!(requests[0], "POST /token");
        assert_eq!(requests[1], "GET /v1.0/my/applications/app-1/submissions");
    }

    #[test]
    fn entitlement_capabilities_map() {
        let profile = br#"<dict>
            <key>application-identifier</key><string>x</string>
            <key>com.apple.security.application-groups</key><array><string>group.x</string></array>
            <key>aps-environment</key><string>production</string>
            <key>com.apple.developer.icloud-container-identifiers</key><array></array>
        </dict>"#;
        assert_eq!(
            entitlement_capabilities(&entitlement_keys(profile)),
            vec!["APP_GROUPS", "PUSH_NOTIFICATIONS", "ICLOUD"],
        );
    }

    #[test]
    fn compatibility_marks_missing_capabilities() {
        let entries = compatibility_entries(
            &["APP_GROUPS".to_string(), "SIRI".to_string()],
            &["APP_GROUPS".to_string()],
        );
        assert_eq!(entries[0]["ok"], json!(true));
        assert_eq!(entries[1]["ok"], json!(false));
        assert_eq!(entries[1]["store"], json!([]));
    }

    #[test]
    fn msix_manifest_capabilities() {
        let manifest = br#"<Capabilities>
            <Capability Name="internetClient" />
            <rescap:Capability Name="runFullTrust" />
            <DeviceCapability Name="microphone" />
        </Capabilities>"#;
        assert_eq!(
            msix_capabilities(manifest),
            vec!["internetClient", "runFullTrust", "microphone"],
        );
    }

    #[test]
    fn appstore_capabilities_flow() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let responses = vec![
                r#"{"data":[{"id":"bundle-1"}]}"#.to_string(),
                r#"{"data":[
                    {"attributes":{"capabilityType":"APP_GROUPS"}},
                    {"attributes":{"capabilityType":"PUSH_NOTIFICATIONS"}}
                ]}"#
                .to_string(),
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

        let dir = std::env::temp_dir().join(format!("store_upload_capabilities_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let key = dir.join("key.p8");
        fs::write(&key, include_str!("../testdata/test_key_ec.pem")).unwrap();

        let capabilities = appstore_capabilities(
            "com.example.app",
            key.to_str().unwrap(),
            "issuer",
            "keyid",
            &format!("http://{address}"),
        )
        .unwrap();

        assert_eq!(capabilities, vec!["APP_GROUPS", "PUSH_NOTIFICATIONS"]);

        let requests = server.join().unwrap();
        assert_eq!(requests[0], "GET /v1/bundleIds?filter[identifier]=com.example.app");
        assert_eq!(requests[1], "GET /v1/bundleIds/bundle-1/bundleIdCapabilities");
    }

    #[test]
    fn http_errors_include_the_response_body() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = read_request(&mut stream);
            let body = r#"{"errors":[{"status":"401","code":"NOT_AUTHORIZED","title":"Authentication credentials are missing or invalid."}]}"#;
            write!(
                stream,
                "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body,
            )
            .unwrap();
        });

        let dir = std::env::temp_dir().join(format!("store_upload_http_error_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let key = dir.join("key.p8");
        fs::write(&key, include_str!("../testdata/test_key_ec.pem")).unwrap();

        let error = appstore_capabilities(
            "com.example.app",
            key.to_str().unwrap(),
            "issuer",
            "keyid",
            &format!("http://{address}"),
        )
        .unwrap_err();

        assert!(error.contains("401"), "{error}");
        assert!(error.contains("NOT_AUTHORIZED"), "{error}");
        server.join().unwrap();
    }

    #[test]
    fn appstore_status_entitlements_flow() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let responses = vec![
                r#"{"data":[{"id":"app-1"}]}"#.to_string(),
                r#"{"data":[
                    {"id":"v1","attributes":{"versionString":"1.1.0","appStoreState":"READY_FOR_SALE"}}
                ]}"#
                .to_string(),
                r#"{"data":[{"id":"b1","attributes":{"version":"43","uploadedDate":"2026-12-17"}}]}"#
                    .to_string(),
                r#"{"data":[{"id":"bundle-1"}]}"#.to_string(),
                r#"{"data":[
                    {"attributes":{"capabilityType":"APP_GROUPS"}},
                    {"attributes":{"capabilityType":"PUSH_NOTIFICATIONS"}}
                ]}"#
                .to_string(),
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

        let dir = std::env::temp_dir().join(format!("store_upload_status_entitlements_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let key = dir.join("key.p8");
        fs::write(&key, include_str!("../testdata/test_key_ec.pem")).unwrap();
        let entitlements = dir.join("app.entitlements");
        fs::write(
            &entitlements,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>aps-environment</key>
    <string>development</string>
    <key>com.apple.developer.siri</key>
    <true/>
    <key>com.apple.security.application-groups</key>
    <array><string>group.com.example</string></array>
</dict>
</plist>"#,
        )
        .unwrap();
        let out = dir.join("status.json");

        status(&[
            "--store".to_string(),
            "appstore".to_string(),
            "--identity".to_string(),
            "com.example.app".to_string(),
            "--credentials".to_string(),
            key.to_str().unwrap().to_string(),
            "--issuer-id".to_string(),
            "issuer".to_string(),
            "--key-id".to_string(),
            "keyid".to_string(),
            "--entitlements".to_string(),
            entitlements.to_str().unwrap().to_string(),
            "--api-endpoint".to_string(),
            format!("http://{address}"),
            "--output".to_string(),
            out.to_str().unwrap().to_string(),
        ])
        .unwrap();

        let report: Value = serde_json::from_str(&fs::read_to_string(&out).unwrap()).unwrap();
        assert!(report["artifact"].is_null());
        let entries = report["compatibility"].as_array().unwrap();
        let siri = entries.iter().find(|entry| entry["name"] == "SIRI").unwrap();
        assert_eq!(siri["ok"], json!(false));

        let requests = server.join().unwrap();
        assert_eq!(requests[3], "GET /v1/bundleIds?filter[identifier]=com.example.app");
    }

    #[test]
    fn appstore_capability_error_is_reported() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let responses = [
                r#"{"data":[{"id":"app-1"}]}"#.to_string(),
                r#"{"data":[]}"#.to_string(),
                r#"{"data":[]}"#.to_string(),
            ];
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let _ = read_request(&mut stream);
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    response.len(),
                    response,
                )
                .unwrap();
            }

            // Individual API keys cannot query provisioning endpoints.
            let (mut stream, _) = listener.accept().unwrap();
            let _ = read_request(&mut stream);
            let body = r#"{"errors":[{"status":"401","code":"NOT_AUTHORIZED"}]}"#;
            write!(
                stream,
                "HTTP/1.1 401 Unauthorized\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body,
            )
            .unwrap();
        });

        let dir = std::env::temp_dir().join(format!("store_upload_capability_error_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let key = dir.join("key.p8");
        fs::write(&key, include_str!("../testdata/test_key_ec.pem")).unwrap();
        let entitlements = dir.join("app.entitlements");
        fs::write(
            &entitlements,
            r#"<plist version="1.0"><dict><key>aps-environment</key><string>development</string></dict></plist>"#,
        )
        .unwrap();
        let out = dir.join("status.json");

        status(&[
            "--store".to_string(),
            "appstore".to_string(),
            "--identity".to_string(),
            "com.example.app".to_string(),
            "--credentials".to_string(),
            key.to_str().unwrap().to_string(),
            "--issuer-id".to_string(),
            "issuer".to_string(),
            "--key-id".to_string(),
            "keyid".to_string(),
            "--entitlements".to_string(),
            entitlements.to_str().unwrap().to_string(),
            "--api-endpoint".to_string(),
            format!("http://{address}"),
            "--output".to_string(),
            out.to_str().unwrap().to_string(),
        ])
        .unwrap();

        let report: Value = serde_json::from_str(&fs::read_to_string(&out).unwrap()).unwrap();
        let error = report["compatibility_error"].as_str().unwrap();
        assert!(error.contains("bundle capabilities"), "{error}");
        assert!(error.contains("401"), "{error}");
        server.join().unwrap();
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
