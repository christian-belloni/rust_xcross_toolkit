//! Validates a macOS provisioning profile and copies it when it is usable.
//!
//! A `.mobileprovision` is a CMS (PKCS#7) SignedData whose content is an XML
//! plist. Only the payload is needed, so it is located by its plist markers
//! instead of parsing the CMS envelope.

use std::env;
use std::fs;
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use keystore_core::{Entry, KeyStoreFormat, Password};
use keystore_pkcs12::Pkcs12Store;
use sha2::{Digest, Sha256};

const USAGE: &str = "\
usage:
  profile_check --input <profile.mobileprovision> [--output <validated.mobileprovision>]
      [--bundle-id <id>] [--team-id <id>] [--now <epoch seconds>] [--min-days <days>]
      [--certificate <cert.pem|.der>]... [--p12 <file> [--password-path <file>]]
      [--metadata <metadata.json>]";

#[derive(Default)]
struct Args {
    input: String,
    output: String,
    bundle_id: String,
    team_id: String,
    now: u64,
    min_days: u64,
    certificates: Vec<String>,
    p12: String,
    password_path: String,
    metadata: String,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args::default();
    let mut index = 0;
    while index < argv.len() {
        let flag = argv[index].as_str();
        let value = argv
            .get(index + 1)
            .ok_or_else(|| format!("{flag} needs a value"))?;
        match flag {
            "--input" => args.input = value.clone(),
            "--output" => args.output = value.clone(),
            "--bundle-id" => args.bundle_id = value.clone(),
            "--team-id" => args.team_id = value.clone(),
            "--now" => args.now = value.parse().map_err(|_| format!("invalid --now: {value}"))?,
            "--min-days" => {
                args.min_days = value
                    .parse()
                    .map_err(|_| format!("invalid --min-days: {value}"))?
            }
            "--certificate" => args.certificates.push(value.clone()),
            "--p12" => args.p12 = value.clone(),
            "--password-path" => args.password_path = value.clone(),
            "--metadata" => args.metadata = value.clone(),
            other => return Err(format!("unknown argument: {other}")),
        }
        index += 2;
    }
    if args.input.is_empty() {
        return Err("--input is required".to_string());
    }
    if args.output.is_empty() && args.metadata.is_empty() {
        return Err("--output or --metadata is required".to_string());
    }
    Ok(args)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Returns the XML plist embedded in the CMS blob.
fn plist_payload(data: &[u8]) -> Option<&[u8]> {
    let start = find(data, b"<?xml")?;
    let end = find(&data[start..], b"</plist>")? + start + b"</plist>".len();
    Some(&data[start..end])
}

/// The parts of a provisioning profile that decide whether it can sign.
#[derive(Debug)]
struct Info {
    name: String,
    team_id: String,
    bundle_id: String,
    kind: String,
    expiration: plist::Date,
    uuid: String,
    certificates: Vec<Vec<u8>>,
}

fn inspect(data: &[u8], now: SystemTime) -> Result<Info, String> {
    let payload = plist_payload(data)
        .ok_or_else(|| "no plist payload found; not a provisioning profile".to_string())?;
    let value = plist::from_bytes::<plist::Value>(payload)
        .map_err(|e| format!("cannot parse the profile: {e}"))?;
    let dictionary = value
        .as_dictionary()
        .ok_or_else(|| "the profile is not a dictionary".to_string())?;

    let name = dictionary
        .get("Name")
        .and_then(|value| value.as_string())
        .unwrap_or("unnamed profile")
        .to_string();

    let expiration = dictionary
        .get("ExpirationDate")
        .and_then(|value| value.as_date())
        .ok_or_else(|| "the profile has no ExpirationDate".to_string())?;
    if SystemTime::from(expiration) <= now {
        return Err(format!(
            "{} expired on {}",
            name,
            expiration.to_xml_format()
        ));
    }

    let team_id = dictionary
        .get("TeamIdentifier")
        .and_then(|value| value.as_array())
        .and_then(|teams| teams.first())
        .and_then(|value| value.as_string())
        .unwrap_or("")
        .to_string();

    let entitlements = dictionary
        .get("Entitlements")
        .and_then(|value| value.as_dictionary());
    let application = entitlements
        .and_then(|entitlements| entitlements.get("application-identifier"))
        .and_then(|value| value.as_string())
        .unwrap_or("");
    let bundle_id = application
        .strip_prefix(&format!("{team_id}."))
        .unwrap_or(application)
        .to_string();

    let development = entitlements
        .and_then(|entitlements| entitlements.get("get-task-allow"))
        .and_then(|value| value.as_boolean())
        .unwrap_or(false);
    let devices = dictionary
        .get("ProvisionedDevices")
        .and_then(|value| value.as_array())
        .is_some_and(|devices| !devices.is_empty());
    let kind = if development {
        "development"
    } else if devices {
        "ad-hoc"
    } else {
        "app-store"
    };

    let uuid = dictionary
        .get("UUID")
        .and_then(|value| value.as_string())
        .unwrap_or("")
        .to_string();

    let certificates = dictionary
        .get("DeveloperCertificates")
        .and_then(|value| value.as_array())
        .into_iter()
        .flatten()
        .filter_map(|value| value.as_data().map(|data| data.to_vec()))
        .collect();

    Ok(Info {
        name,
        team_id,
        bundle_id,
        kind: kind.to_string(),
        expiration: expiration.clone(),
        uuid,
        certificates,
    })
}

fn validate(info: &Info, bundle_id: &str, team_id: &str, now: SystemTime, min_days: u64) -> Result<(), String> {
    if !team_id.is_empty() && info.team_id != team_id {
        return Err(format!("{} is for team {}, not {team_id}", info.name, info.team_id));
    }
    if !bundle_id.is_empty() && info.bundle_id != bundle_id {
        return Err(format!(
            "{} is for {}, not {bundle_id}",
            info.name, info.bundle_id
        ));
    }
    if min_days > 0 {
        let remaining = SystemTime::from(info.expiration)
            .duration_since(now)
            .unwrap_or_default();
        if remaining < Duration::from_secs(min_days * 24 * 60 * 60) {
            return Err(format!(
                "{} expires on {} ({} days left, {min_days} required)",
                info.name,
                info.expiration.to_xml_format(),
                remaining.as_secs() / (24 * 60 * 60)
            ));
        }
    }
    Ok(())
}

fn fingerprint(certificate: &[u8]) -> String {
    let digest = Sha256::digest(certificate);
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256:{hex}")
}

fn certificate_der(data: &[u8]) -> Result<Vec<u8>, String> {
    if let Ok(text) = std::str::from_utf8(data) {
        if text.contains("-----BEGIN") {
            return keystore_core::pem::decode_first(text, None)
                .map_err(|e| format!("invalid certificate: {e}"));
        }
    }
    Ok(data.to_vec())
}

/// Certificates that may sign with this profile: explicit files and every
/// certificate in a PKCS#12 bundle.
fn expected_certificates(args: &Args) -> Result<Vec<Vec<u8>>, String> {
    let mut certificates = Vec::new();
    for path in &args.certificates {
        let data = fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        certificates.push(certificate_der(&data)?);
    }
    if !args.p12.is_empty() {
        let password = if args.password_path.is_empty() {
            env::var("PROFILE_CHECK_P12_PASSWORD").unwrap_or_default()
        } else {
            fs::read_to_string(&args.password_path)
                .map_err(|e| format!("cannot read {}: {e}", args.password_path))?
                .trim_end()
                .to_string()
        };
        let data = fs::read(&args.p12).map_err(|e| format!("cannot read {}: {e}", args.p12))?;
        let store = Pkcs12Store::parse(&data, &Password::new(&password))
            .map_err(|e| format!("cannot open {}: {e}", args.p12))?;
        for entry in store.to_key_store().values() {
            match entry {
                Entry::PrivateKey { chain, .. } => {
                    certificates.extend(chain.iter().map(|certificate| certificate.0.clone()))
                }
                Entry::TrustedCert(certificate) => certificates.push(certificate.0.clone()),
                Entry::SecretKey { .. } => {}
            }
        }
    }
    Ok(certificates)
}

/// The fingerprints of the expected certificates the profile embeds.
fn match_certificates(info: &Info, expected: &[Vec<u8>]) -> Result<Vec<String>, String> {
    let mut matched = Vec::new();
    for certificate in &info.certificates {
        if expected.iter().any(|candidate| candidate == certificate) {
            let fingerprint = fingerprint(certificate);
            if !matched.contains(&fingerprint) {
                matched.push(fingerprint);
            }
        }
    }
    if !expected.is_empty() && matched.is_empty() {
        let profile: Vec<String> = info.certificates.iter().map(|c| fingerprint(c)).collect();
        let wanted: Vec<String> = expected.iter().map(|c| fingerprint(c)).collect();
        return Err(format!(
            "{} does not contain a signing certificate (profile: [{}]; expected: [{}])",
            info.name,
            profile.join(", "),
            wanted.join(", ")
        ));
    }
    Ok(matched)
}

fn metadata(info: &Info, matched: &[String]) -> serde_json::Value {
    serde_json::json!({
        "name": info.name,
        "team_id": info.team_id,
        "bundle_id": info.bundle_id,
        "kind": info.kind,
        "expiration": info.expiration.to_xml_format(),
        "uuid": info.uuid,
        "certificates": info.certificates.iter().map(|c| fingerprint(c)).collect::<Vec<_>>(),
        "matched_certificates": matched,
    })
}

fn run(args: &Args) -> Result<(), String> {
    let data = fs::read(&args.input).map_err(|e| format!("cannot read {}: {e}", args.input))?;
    let now = if args.now > 0 {
        UNIX_EPOCH + Duration::from_secs(args.now)
    } else {
        SystemTime::now()
    };
    let info = inspect(&data, now)?;
    validate(&info, &args.bundle_id, &args.team_id, now, args.min_days)?;
    let matched = match_certificates(&info, &expected_certificates(args)?)?;
    if !args.metadata.is_empty() {
        let text = serde_json::to_string_pretty(&metadata(&info, &matched))
            .map_err(|e| format!("cannot write metadata: {e}"))?;
        fs::write(&args.metadata, text + "\n")
            .map_err(|e| format!("cannot write {}: {e}", args.metadata))?;
    }
    if !args.output.is_empty() {
        fs::copy(&args.input, &args.output)
            .map_err(|e| format!("cannot write {}: {e}", args.output))?;
    }
    println!(
        "{} (team {}, bundle {}, {}, expires {})",
        info.name,
        info.team_id,
        info.bundle_id,
        info.kind,
        info.expiration.to_xml_format()
    );
    Ok(())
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
    match parse_args(&argv).and_then(|args| run(&args)) {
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

    fn profile(expiration: &str, team: &str, bundle: &str, extra: &str) -> Vec<u8> {
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">
<plist version=\"1.0\"><dict>
<key>Name</key><string>Test Profile</string>
<key>UUID</key><string>0000-1111</string>
<key>ExpirationDate</key><date>{expiration}</date>
<key>TeamIdentifier</key><array><string>{team}</string></array>
<key>Entitlements</key><dict>
<key>application-identifier</key><string>{team}.{bundle}</string>
</dict>
{extra}
</dict></plist>"
        );
        // A minimal CMS-like wrapper around the payload.
        let mut data = vec![0x30, 0x80, 0x06, 0x09];
        data.extend_from_slice(plist.as_bytes());
        data.extend_from_slice(&[0x00, 0x00]);
        data
    }

    fn now() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }

    fn parse(data: &[u8]) -> Info {
        inspect(data, now()).unwrap()
    }

    #[test]
    fn extracts_the_plist_payload() {
        let data = profile("2030-01-01T00:00:00Z", "TEAM1234", "com.example.app", "");
        let payload = plist_payload(&data).unwrap();
        assert!(payload.starts_with(b"<?xml"));
        assert!(payload.ends_with(b"</plist>"));
        assert!(plist_payload(b"nothing").is_none());
    }

    #[test]
    fn accepts_a_matching_profile() {
        let info = parse(&profile(
            "2030-01-01T00:00:00Z",
            "TEAM1234",
            "com.example.app",
            "",
        ));
        assert_eq!(info.team_id, "TEAM1234");
        assert_eq!(info.bundle_id, "com.example.app");
        assert_eq!(info.uuid, "0000-1111");
        validate(&info, "com.example.app", "TEAM1234", now(), 0).unwrap();
    }

    #[test]
    fn rejects_expired_profiles() {
        let error = inspect(
            &profile("2020-01-01T00:00:00Z", "TEAM1234", "com.example.app", ""),
            now(),
        )
        .unwrap_err();
        assert!(error.contains("expired"), "{error}");
    }

    #[test]
    fn rejects_profiles_expiring_too_soon() {
        let info = parse(&profile(
            "2030-01-01T00:00:00Z",
            "TEAM1234",
            "com.example.app",
            "",
        ));
        // 2030-01-01 is 1461 days after the fixed now.
        let error = validate(&info, "", "", now(), 2000).unwrap_err();
        assert!(error.contains("required"), "{error}");
        validate(&info, "", "", now(), 1000).unwrap();
    }

    #[test]
    fn rejects_other_bundles_or_teams() {
        let info = parse(&profile(
            "2030-01-01T00:00:00Z",
            "TEAM1234",
            "com.example.app",
            "",
        ));
        assert!(validate(&info, "com.example.other", "TEAM1234", now(), 0)
            .unwrap_err()
            .contains("com.example.other"));
        assert!(validate(&info, "com.example.app", "OTHERTEAM", now(), 0)
            .unwrap_err()
            .contains("OTHERTEAM"));
    }

    #[test]
    fn rejects_non_profiles() {
        assert!(inspect(b"junk", now()).is_err());
    }

    fn with_certificates(certificates: &[&[u8]]) -> Vec<u8> {
        let mut extra = String::from("<key>DeveloperCertificates</key><array>");
        for certificate in certificates {
            extra.push_str(&format!(
                "<data>{}</data>",
                keystore_core::pem::base64_encode(certificate)
            ));
        }
        extra.push_str("</array>");
        profile("2030-01-01T00:00:00Z", "TEAM1234", "com.example.app", &extra)
    }

    #[test]
    fn matches_signing_certificates() {
        let info = parse(&with_certificates(&[b"cert-one", b"cert-two"]));
        assert_eq!(info.certificates, vec![b"cert-one".to_vec(), b"cert-two".to_vec()]);
        let matched = match_certificates(&info, &[b"cert-two".to_vec()]).unwrap();
        assert_eq!(matched, vec![fingerprint(b"cert-two")]);
        let error = match_certificates(&info, &[b"another".to_vec()]).unwrap_err();
        assert!(error.contains("does not contain"), "{error}");
        // No expectation means no restriction.
        assert!(match_certificates(&info, &[]).unwrap().is_empty());
    }

    #[test]
    fn reads_certificates_from_a_p12() {
        let mut store = keystore_core::KeyStore::new();
        store.insert(
            "cert",
            Entry::TrustedCert(keystore_core::Certificate(b"p12-cert".to_vec())),
        );
        let password = "secret";
        let p12 = Pkcs12Store::with_params(
            &store,
            &keystore_pkcs12::Pkcs12Params::jdk_default(),
        )
        .unwrap()
        .encode(&Password::new(password))
        .unwrap();

        let dir = tempfile::tempdir().unwrap();
        let p12_path = dir.path().join("signing.p12");
        let password_path = dir.path().join("password");
        fs::write(&p12_path, &p12).unwrap();
        fs::write(&password_path, password).unwrap();
        let args = Args {
            p12: p12_path.to_str().unwrap().to_string(),
            password_path: password_path.to_str().unwrap().to_string(),
            ..Args::default()
        };
        assert_eq!(
            expected_certificates(&args).unwrap(),
            vec![b"p12-cert".to_vec()]
        );
    }

    #[test]
    fn metadata_has_expiry_bundle_and_team() {
        let info = parse(&with_certificates(&[b"cert-one"]));
        let value = metadata(&info, &[fingerprint(b"cert-one")]);
        assert_eq!(value["team_id"], "TEAM1234");
        assert_eq!(value["bundle_id"], "com.example.app");
        assert_eq!(value["kind"], "app-store");
        assert_eq!(value["uuid"], "0000-1111");
        assert_eq!(value["expiration"], "2030-01-01T00:00:00Z");
        assert_eq!(value["matched_certificates"][0], fingerprint(b"cert-one"));
    }
}
