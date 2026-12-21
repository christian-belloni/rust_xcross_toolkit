//! Submits macOS artifacts to Apple's Notary API and polls the result.
//!
//! This is the portable backend of the packaging toolchain's `notarize`: it
//! talks to the Notary API directly, so both team keys and individual keys
//! work (individual keys authenticate with `sub: user` and no issuer, which
//! rcodesign cannot express). Stapling is delegated to an external tool
//! (`rcodesign staple`).

use std::env;
use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::Utc;
use hmac::{Hmac, KeyInit, Mac};
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

// The S3 region Apple's notary service uses for uploads.
const S3_REGION: &str = "us-west-2";

const USAGE: &str = "\
usage:
  notary submit --input <artifact> --output <submission.json>
      --key <p8> --key-id <id> [--issuer <id>]
  notary wait --submission <submission.json> --output <status.json>
      --key <p8> --key-id <id> [--issuer <id>]
      [--timeout <seconds>] [--poll-interval <seconds>]
  notary staple --input <artifact> --output <artifact>
      --status <status.json> [--staple-tool <path>] [--work-dir <dir>]
      [--no-staple]
  [--api-endpoint <url>] [--dry-run]";

const DEFAULT_ENDPOINT: &str = "https://appstoreconnect.apple.com";

// Apple rejects App Store Connect tokens that live longer than 20 minutes.
const TOKEN_LIFETIME: u64 = 600;

#[derive(Default)]
struct Args {
    command: String,
    input: String,
    output: String,
    key: String,
    key_id: String,
    issuer: String,
    submission: String,
    status: String,
    staple_tool: String,
    work_dir: String,
    api_endpoint: String,
    s3_endpoint: String,
    timeout: u64,
    poll_interval: u64,
    dry_run: bool,
    no_staple: bool,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        api_endpoint: DEFAULT_ENDPOINT.to_string(),
        poll_interval: 20,
        timeout: 3600,
        ..Default::default()
    };
    let mut index = 0;
    if let Some(command) = argv.first() {
        args.command = command.clone();
        index = 1;
    }
    while index < argv.len() {
        let flag = argv[index].as_str();
        match flag {
            "--dry-run" => {
                args.dry_run = true;
                index += 1;
                continue;
            }
            "--no-staple" => {
                args.no_staple = true;
                index += 1;
                continue;
            }
            _ => {}
        }
        let value = argv
            .get(index + 1)
            .ok_or_else(|| format!("{flag} needs a value"))?;
        match flag {
            "--input" => args.input = value.clone(),
            "--output" => args.output = value.clone(),
            "--key" => args.key = value.clone(),
            "--key-id" => args.key_id = value.clone(),
            "--issuer" => args.issuer = value.clone(),
            "--submission" => args.submission = value.clone(),
            "--status" => args.status = value.clone(),
            "--staple-tool" => args.staple_tool = value.clone(),
            "--work-dir" => args.work_dir = value.clone(),
            "--api-endpoint" => args.api_endpoint = value.trim_end_matches('/').to_string(),
            "--s3-endpoint" => args.s3_endpoint = value.trim_end_matches('/').to_string(),
            "--timeout" => args.timeout = value.parse().map_err(|_| format!("invalid --timeout: {value}"))?,
            "--poll-interval" => args.poll_interval = value.parse().map_err(|_| format!("invalid --poll-interval: {value}"))?,
            other => return Err(format!("unknown argument: {other}")),
        }
        index += 2;
    }
    if args.command.is_empty() {
        return Err("a subcommand is required".to_string());
    }
    Ok(args)
}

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

fn token_claims(issuer: &str, now: u64) -> Value {
    let mut claims = json!({
        "iat": now,
        "exp": now + TOKEN_LIFETIME,
        "aud": "appstoreconnect-v1",
    });
    // Team keys identify themselves with `iss`; individual keys use
    // `sub: "user"` instead and must not set `iss`.
    if issuer.is_empty() {
        claims["sub"] = json!("user");
    } else {
        claims["iss"] = json!(issuer);
    }
    claims
}

fn appstore_jwt(issuer: &str, key_id: &str, key: &[u8]) -> Result<String, String> {
    if key_id.is_empty() {
        return Err("--key-id is required".to_string());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let mut header = Header::new(Algorithm::ES256);
    header.kid = Some(key_id.to_string());
    let encoding_key =
        EncodingKey::from_ec_pem(key).map_err(|e| format!("invalid EC key: {e}"))?;
    encode(&header, &token_claims(issuer, now), &encoding_key)
        .map_err(|e| format!("cannot sign JWT: {e}"))
}

fn jwt(args: &Args) -> Result<String, String> {
    let key = fs::read(&args.key).map_err(|e| format!("cannot read {}: {e}", args.key))?;
    appstore_jwt(&args.issuer, &args.key_id, &key)
}

fn read_json_response(response: &mut ureq::http::Response<ureq::Body>) -> Result<Value, String> {
    let status = response.status();
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("cannot read response: {e}"))?;
    if !status.is_success() {
        return Err(format!("http status {}: {}", status.as_u16(), text.trim()));
    }
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|e| format!("invalid JSON response: {e}: {text}"))
}

fn read_json(path: &str) -> Result<Value, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("{path} is not JSON: {e}"))
}

fn write_json(path: &str, value: &Value) -> Result<(), String> {
    let mut text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    text.push('\n');
    fs::write(path, text).map_err(|e| format!("cannot write {path}: {e}"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn sha256_hex(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

fn sha256_file(path: &str) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| format!("cannot open {path}: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let read = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(data);
    mac.finalize().into_bytes().into()
}

fn signing_key(secret: &str, date: &str) -> [u8; 32] {
    let date_key = hmac_sha256(format!("AWS4{secret}").as_bytes(), date.as_bytes());
    let region_key = hmac_sha256(&date_key, S3_REGION.as_bytes());
    let service_key = hmac_sha256(&region_key, b"s3");
    hmac_sha256(&service_key, b"aws4_request")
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

fn create_submission(args: &Args, digest: &str, name: &str) -> Result<Value, String> {
    let token = jwt(args)?;
    let mut response = http()
        .post(format!("{}/notary/v2/submissions", args.api_endpoint))
        .header("Authorization", format!("Bearer {token}"))
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .send(
            serde_json::to_string(&json!({
                "notifications": [],
                "sha256": digest,
                "submissionName": name,
            }))
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("request failed: {e}"))?;
    read_json_response(&mut response)
}

/// Uploads the artifact to the S3 location the notary service assigned to it.
fn upload_s3(args: &Args, submission: &Value, path: &str, payload_hash: &str) -> Result<(), String> {
    let attributes = &submission["data"]["attributes"];
    let text = |key: &str| attributes[key].as_str().unwrap_or("").to_string();
    let bucket = text("bucket");
    let object = text("object");
    let access_key = text("awsAccessKeyId");
    let secret_key = text("awsSecretAccessKey");
    let session_token = text("awsSessionToken");
    if bucket.is_empty() || object.is_empty() || access_key.is_empty() {
        return Err(format!(
            "the notary service returned no upload location: {submission}"
        ));
    }

    let endpoint = if args.s3_endpoint.is_empty() {
        format!("https://{bucket}.s3.{S3_REGION}.amazonaws.com")
    } else {
        args.s3_endpoint.clone()
    };
    let uri = format!("/{}", uri_encode_path(object.trim_start_matches('/')));
    let url = format!("{endpoint}{uri}");
    let host = url
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(&url)
        .split('/')
        .next()
        .unwrap_or("")
        .to_string();

    // AWS signature version 4 for a single PUT request.
    let now = Utc::now();
    let amz_date = now.format("%Y%m%dT%H%M%SZ").to_string();
    let date = now.format("%Y%m%d").to_string();
    let signed_headers = "host;x-amz-content-sha256;x-amz-date;x-amz-security-token";
    let canonical_headers = format!(
        "host:{host}\nx-amz-content-sha256:{payload_hash}\nx-amz-date:{amz_date}\nx-amz-security-token:{session_token}\n"
    );
    let canonical_request = format!(
        "PUT\n{uri}\n\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    );
    let scope = format!("{date}/{S3_REGION}/s3/aws4_request");
    let string_to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical_request.as_bytes())
    );
    let signature = hex(&hmac_sha256(&signing_key(&secret_key, &date), string_to_sign.as_bytes()));
    let authorization = format!(
        "AWS4-HMAC-SHA256 Credential={access_key}/{scope}, SignedHeaders={signed_headers}, Signature={signature}"
    );

    let file = fs::File::open(path).map_err(|e| format!("cannot open {path}: {e}"))?;
    let mut response = http()
        .put(&url)
        .header("x-amz-content-sha256", payload_hash)
        .header("x-amz-date", amz_date)
        .header("x-amz-security-token", session_token)
        .header("Authorization", authorization)
        .send(file)
        .map_err(|e| format!("upload failed: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        let body = response
            .body_mut()
            .read_to_string()
            .unwrap_or_else(|_| "".to_string());
        return Err(format!("upload failed: http status {}: {}", status.as_u16(), body.trim()));
    }
    Ok(())
}

fn submit(args: &Args) -> Result<(), String> {
    if args.dry_run {
        return write_json(&args.output, &json!({"id": "dry-run", "status": "In Progress"}));
    }

    // Two phases: register the submission (with its digest) and upload the
    // artifact to the S3 location Apple returns. Posting the file directly is
    // rejected with 413 for real installers.
    let digest = sha256_file(&args.input)?;
    let name = Path::new(&args.input)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("artifact");
    let submission = create_submission(args, &digest, name)?;

    let id = submission["data"]["id"].as_str().unwrap_or("");
    if id.is_empty() {
        return Err(format!("the notary service returned no submission id: {submission}"));
    }
    upload_s3(args, &submission, &args.input, &digest)?;
    write_json(&args.output, &json!({"id": id, "status": "In Progress"}))
}

fn submission_status(args: &Args, id: &str) -> Result<Value, String> {
    let token = jwt(args)?;
    let mut response = http()
        .get(format!("{}/notary/v2/submissions/{id}", args.api_endpoint))
        .header("Authorization", format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("request failed: {e}"))?;
    read_json_response(&mut response)
}

fn notary_log(args: &Args, id: &str) -> String {
    let result = (|| -> Result<String, String> {
        let token = jwt(args)?;
        let mut response = http()
            .get(format!("{}/notary/v2/submissions/{id}/logs", args.api_endpoint))
            .header("Authorization", format!("Bearer {token}"))
            .call()
            .map_err(|e| e.to_string())?;
        let value = read_json_response(&mut response)?;
        let url = value["data"]["attributes"]["developerLogUrl"]
            .as_str()
            .unwrap_or("");
        if url.is_empty() {
            return Ok(value.to_string());
        }
        let mut log = http().get(url).call().map_err(|e| e.to_string())?;
        log.body_mut().read_to_string().map_err(|e| e.to_string())
    })();
    result.unwrap_or_else(|e| format!("cannot fetch the notarization log: {e}"))
}

fn wait(args: &Args) -> Result<(), String> {
    let submission = read_json(&args.submission)?;
    let id = submission["id"].as_str().unwrap_or("").to_string();
    if id.is_empty() {
        return Err(format!("{} has no submission id", args.submission));
    }

    if args.dry_run {
        return write_json(&args.output, &json!({"id": id, "status": "Accepted"}));
    }

    let deadline = Instant::now() + Duration::from_secs(args.timeout);
    loop {
        let value = submission_status(args, &id)?;
        let status = value["data"]["attributes"]["status"]
            .as_str()
            .unwrap_or("")
            .to_string();
        eprintln!("notarization {id}: {}", if status.is_empty() { "submitted" } else { &status });
        if status != "In Progress" && !status.is_empty() {
            if status != "Accepted" {
                return Err(format!(
                    "notarization {id} finished with {status}\n{}",
                    notary_log(args, &id)
                ));
            }
            return write_json(&args.output, &json!({"id": id, "status": status}));
        }
        if Instant::now() > deadline {
            return Err(format!("timed out waiting for notarization {id}"));
        }
        std::thread::sleep(Duration::from_secs(args.poll_interval));
    }
}

fn make_writable(path: &Path) -> Result<(), String> {
    let mut permissions = fs::metadata(path)
        .map_err(|e| format!("cannot stat {}: {e}", path.display()))?
        .permissions();
    permissions.set_readonly(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(permissions.mode() | 0o200);
    }
    fs::set_permissions(path, permissions)
        .map_err(|e| format!("cannot make {} writable: {e}", path.display()))
}

fn staple(args: &Args) -> Result<(), String> {
    let status = read_json(&args.status)?;
    let status = status["status"].as_str().unwrap_or("");
    if status != "Accepted" {
        return Err(format!(
            "notarization is {}; nothing to staple",
            if status.is_empty() { "unknown" } else { status }
        ));
    }

    fs::copy(&args.input, &args.output)
        .map_err(|e| format!("cannot copy {} to {}: {e}", args.input, args.output))?;

    // A declared work directory is writable in the sandbox, so the stapler
    // can create sibling files there. It is created even for dry runs: Bazel
    // expects the declared directory output to exist.
    let work = if args.work_dir.is_empty() {
        None
    } else {
        let work = Path::new(&args.work_dir);
        fs::create_dir_all(work)
            .map_err(|e| format!("cannot create {}: {e}", work.display()))?;
        Some(work.to_path_buf())
    };

    if args.no_staple || args.dry_run {
        return Ok(());
    }
    if args.staple_tool.is_empty() {
        return Err("--staple-tool is required to staple".to_string());
    }

    let staged = match &work {
        Some(work) => {
            let name = Path::new(&args.output)
                .file_name()
                .map(|name| name.to_os_string())
                .unwrap_or_else(|| "artifact".into());
            let staged = work.join(name);
            fs::copy(&args.output, &staged).map_err(|e| {
                format!("cannot copy {} to {}: {e}", args.output, staged.display())
            })?;
            make_writable(&staged)?;
            Some(staged)
        }
        None => {
            make_writable(Path::new(&args.output))?;
            None
        }
    };

    let target = staged.as_deref().unwrap_or(Path::new(&args.output));
    let result = Command::new(&args.staple_tool)
        .arg("staple")
        .arg(target)
        .status()
        .map_err(|e| format!("cannot run {}: {e}", args.staple_tool))?;
    if !result.success() {
        return Err(format!("{} staple failed: {result}", args.staple_tool));
    }
    if let Some(staged) = staged {
        make_writable(Path::new(&args.output))?;
        fs::copy(&staged, &args.output).map_err(|e| {
            format!("cannot copy {} to {}: {e}", staged.display(), args.output)
        })?;
        fs::remove_file(&staged).map_err(|e| {
            format!("cannot remove {}: {e}", staged.display())
        })?;
    }
    Ok(())
}

fn run(args: &Args) -> Result<(), String> {
    match args.command.as_str() {
        "submit" => submit(args),
        "wait" => wait(args),
        "staple" => staple(args),
        other => Err(format!("unknown subcommand: {other}")),
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = env::args().skip(1).collect();
    if argv.is_empty() || argv.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{USAGE}");
        return if argv.is_empty() {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    }

    let result = parse_args(&argv).and_then(|args| run(&args));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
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

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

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

    type Requests = Vec<(String, String, String, Vec<u8>)>;

    fn serve(responses: Vec<&'static str>) -> (String, thread::JoinHandle<Requests>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let mut requests = Vec::new();
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                requests.push(read_request(&mut stream));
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
        (format!("http://{address}"), server)
    }

    const TEST_KEY: &str = include_str!("../testdata/test_key.p8");

    fn key_file(directory: &Path) -> String {
        let path = directory.join("key.p8");
        fs::write(&path, TEST_KEY).unwrap();
        path.to_str().unwrap().to_string()
    }

    #[test]
    fn parses_arguments() {
        let args = parse_args(&strings(&[
            "submit",
            "--input", "a.pkg",
            "--output", "s.json",
            "--key", "k.p8",
            "--key-id", "KEY",
            "--issuer", "issuer",
            "--dry-run",
        ]))
        .unwrap();
        assert_eq!(args.command, "submit");
        assert_eq!(args.input, "a.pkg");
        assert_eq!(args.issuer, "issuer");
        assert!(args.dry_run);
        assert_eq!(args.timeout, 3600);
        assert_eq!(args.api_endpoint, DEFAULT_ENDPOINT);
    }

    #[test]
    fn rejects_bad_arguments() {
        assert!(parse_args(&strings(&[])).is_err());
        assert!(parse_args(&strings(&["submit", "--input"])).is_err());
        assert!(parse_args(&strings(&["submit", "--bogus", "x"])).is_err());
        assert!(parse_args(&strings(&["wait", "--timeout", "soon"])).is_err());
    }

    #[test]
    fn team_keys_use_issuer_individual_keys_use_subject() {
        let team = token_claims("issuer-id", 100);
        assert_eq!(team["iss"], "issuer-id");
        assert!(team.get("sub").is_none());
        assert_eq!(team["exp"], 100 + TOKEN_LIFETIME);

        let individual = token_claims("", 100);
        assert_eq!(individual["sub"], "user");
        assert!(individual.get("iss").is_none());
    }

    #[test]
    fn signs_a_jwt() {
        let token = appstore_jwt("", "KEYID123", TEST_KEY.as_bytes()).unwrap();
        assert_eq!(token.split('.').count(), 3);
        assert!(appstore_jwt("", "", TEST_KEY.as_bytes()).is_err());
        assert!(appstore_jwt("", "KEY", b"not a key").is_err());
    }

    #[test]
    fn hashes_files() {
        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("app.pkg");
        fs::write(&input, b"payload").unwrap();
        // sha256("payload")
        assert_eq!(
            sha256_file(input.to_str().unwrap()).unwrap(),
            "239f59ed55e737c77147cf55ad0c1b030b6d7ee748a7426952f9b852d5a935e5"
        );
    }

    #[test]
    fn encodes_s3_paths() {
        assert_eq!(uri_encode_path("key/object.pkg"), "key/object.pkg");
        assert_eq!(uri_encode_path("a b+c"), "a%20b%2Bc");
    }

    #[test]
    fn dry_runs_write_the_expected_files() {
        let directory = tempfile::tempdir().unwrap();
        let output = directory.path().join("submission.json");
        submit(&Args {
            dry_run: true,
            output: output.to_str().unwrap().to_string(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(read_json(output.to_str().unwrap()).unwrap()["id"], "dry-run");

        let status = directory.path().join("status.json");
        wait(&Args {
            dry_run: true,
            submission: output.to_str().unwrap().to_string(),
            output: status.to_str().unwrap().to_string(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(read_json(status.to_str().unwrap()).unwrap()["status"], "Accepted");
    }

    #[test]
    fn submits_to_the_notary_api() {
        let (endpoint, server) = serve(vec![
            r#"{"data":{"id":"sub-1","attributes":{"awsAccessKeyId":"AKID","awsSecretAccessKey":"SECRET","awsSessionToken":"TOKEN","bucket":"bucket","object":"key/object.pkg"}},"meta":{}}"#,
            "",
        ]);
        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("app.pkg");
        fs::write(&input, b"payload").unwrap();
        let output = directory.path().join("submission.json");

        submit(&Args {
            api_endpoint: endpoint.clone(),
            s3_endpoint: endpoint,
            input: input.to_str().unwrap().to_string(),
            output: output.to_str().unwrap().to_string(),
            key: key_file(directory.path()),
            key_id: "KEYID".to_string(),
            ..Default::default()
        })
        .unwrap();

        let requests = server.join().unwrap();
        assert_eq!(requests[0].0, "POST");
        assert_eq!(requests[0].1, "/notary/v2/submissions");
        let body = String::from_utf8_lossy(&requests[0].3);
        assert!(body.contains("\"submissionName\":\"app.pkg\""), "{body}");
        assert!(body.contains("\"sha256\":"), "{body}");

        assert_eq!(requests[1].0, "PUT");
        assert_eq!(requests[1].1, "/key/object.pkg");
        assert!(
            requests[1].2.contains("authorization: aws4-hmac-sha256 credential=akid/"),
            "{}",
            requests[1].2
        );
        assert_eq!(requests[1].3, b"payload");

        assert_eq!(
            read_json(output.to_str().unwrap()).unwrap(),
            json!({"id": "sub-1", "status": "In Progress"})
        );
    }

    #[test]
    fn waits_for_the_notary_api() {
        let (endpoint, server) = serve(vec![
            r#"{"data":{"id":"sub-1","attributes":{"status":"In Progress"}}}"#,
            r#"{"data":{"id":"sub-1","attributes":{"status":"Accepted"}}}"#,
        ]);
        let directory = tempfile::tempdir().unwrap();
        let submission = directory.path().join("submission.json");
        write_json(
            submission.to_str().unwrap(),
            &json!({"id": "sub-1", "status": "In Progress"}),
        )
        .unwrap();
        let output = directory.path().join("status.json");

        wait(&Args {
            api_endpoint: endpoint,
            submission: submission.to_str().unwrap().to_string(),
            output: output.to_str().unwrap().to_string(),
            key: key_file(directory.path()),
            key_id: "KEYID".to_string(),
            poll_interval: 0,
            timeout: 60,
            ..Default::default()
        })
        .unwrap();

        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].1, "/notary/v2/submissions/sub-1");
        assert_eq!(
            read_json(output.to_str().unwrap()).unwrap(),
            json!({"id": "sub-1", "status": "Accepted"})
        );
    }

    #[test]
    fn reports_a_rejected_submission() {
        let (endpoint, server) = serve(vec![
            r#"{"data":{"id":"sub-1","attributes":{"status":"Invalid"}}}"#,
            r#"{"data":{"attributes":{"developerLogUrl":""}}}"#,
        ]);
        let directory = tempfile::tempdir().unwrap();
        let submission = directory.path().join("submission.json");
        write_json(
            submission.to_str().unwrap(),
            &json!({"id": "sub-1", "status": "In Progress"}),
        )
        .unwrap();

        let error = wait(&Args {
            api_endpoint: endpoint,
            submission: submission.to_str().unwrap().to_string(),
            output: directory.path().join("status.json").to_str().unwrap().to_string(),
            key: key_file(directory.path()),
            key_id: "KEYID".to_string(),
            poll_interval: 0,
            timeout: 60,
            ..Default::default()
        })
        .unwrap_err();
        assert!(error.contains("finished with Invalid"), "{error}");
        server.join().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn staples_with_the_external_tool() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("in.pkg");
        fs::write(&input, b"payload").unwrap();
        // Bazel inputs are read-only, and fs::copy keeps the mode.
        fs::set_permissions(&input, fs::Permissions::from_mode(0o444)).unwrap();
        let status = directory.path().join("status.json");
        write_json(status.to_str().unwrap(), &json!({"status": "Accepted"})).unwrap();

        let tool = directory.path().join("staple-tool");
        fs::write(
            &tool,
            "#!/bin/sh\necho \"$@\" >> \"$(dirname \"$0\")/calls\"\nprintf stapled >> \"$2\"\n",
        )
        .unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();

        let output = directory.path().join("out.pkg");
        let work = directory.path().join("work");
        staple(&Args {
            input: input.to_str().unwrap().to_string(),
            output: output.to_str().unwrap().to_string(),
            status: status.to_str().unwrap().to_string(),
            staple_tool: tool.to_str().unwrap().to_string(),
            work_dir: work.to_str().unwrap().to_string(),
            ..Default::default()
        })
        .unwrap();

        assert_eq!(fs::read(&output).unwrap(), b"payloadstapled");
        let calls = fs::read_to_string(directory.path().join("calls")).unwrap();
        // The stapler works inside the declared work directory.
        assert_eq!(
            calls,
            format!("staple {}\n", work.join("out.pkg").display())
        );
        assert_eq!(fs::read_dir(&work).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn staples_in_place_without_a_work_dir() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("in.pkg");
        fs::write(&input, b"payload").unwrap();
        fs::set_permissions(&input, fs::Permissions::from_mode(0o444)).unwrap();
        let status = directory.path().join("status.json");
        write_json(status.to_str().unwrap(), &json!({"status": "Accepted"})).unwrap();

        let tool = directory.path().join("staple-tool");
        fs::write(
            &tool,
            "#!/bin/sh\necho \"$@\" >> \"$(dirname \"$0\")/calls\"\nprintf stapled >> \"$2\"\n",
        )
        .unwrap();
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).unwrap();

        let output = directory.path().join("out.pkg");
        staple(&Args {
            input: input.to_str().unwrap().to_string(),
            output: output.to_str().unwrap().to_string(),
            status: status.to_str().unwrap().to_string(),
            staple_tool: tool.to_str().unwrap().to_string(),
            ..Default::default()
        })
        .unwrap();

        assert_eq!(fs::read(&output).unwrap(), b"payloadstapled");
        assert!(!fs::metadata(&output).unwrap().permissions().readonly());
        assert_eq!(
            fs::read_to_string(directory.path().join("calls")).unwrap(),
            format!("staple {}\n", output.display())
        );
    }
}
