//! Validates an Apple provisioning profile and copies it when it is usable.
//!
//! The profile payload parsing lives in the shared `apple_profile` crate; this
//! tool adds the file inputs (certificates, PKCS#12 passwords), the JSON
//! metadata output and the CLI.

use std::env;
use std::fs;
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use apple_profile::{match_certificates, validate, Profile};
use keystore_core::{Entry, KeyStoreFormat, Password};
use keystore_pkcs12::Pkcs12Store;

const USAGE: &str = "\
usage:
  profile_check --input <profile.mobileprovision|profile.provisionprofile>
      [--output <validated profile>]
      [--bundle-id <id>] [--team-id <id>] [--kind <kind>]
      [--now <epoch seconds>] [--min-days <days>]
      [--certificate <cert.pem|.der>]... [--p12 <file> [--password-path <file>]]
      [--metadata <metadata.json>]";

#[derive(Default)]
struct Args {
    input: String,
    output: String,
    bundle_id: String,
    team_id: String,
    kind: String,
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
            "--kind" => args.kind = value.clone(),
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

fn run(args: &Args) -> Result<(), String> {
    let data = fs::read(&args.input).map_err(|e| format!("cannot read {}: {e}", args.input))?;
    let now = if args.now > 0 {
        UNIX_EPOCH + Duration::from_secs(args.now)
    } else {
        SystemTime::now()
    };
    let info = Profile::inspect(&data, now)?;
    validate(&info, &args.bundle_id, &args.team_id, now, args.min_days, &args.kind)?;
    let matched = match_certificates(&info, &expected_certificates(args)?)?;
    if !args.metadata.is_empty() {
        let text = serde_json::to_string_pretty(&info.metadata(&matched))
            .map_err(|e| format!("cannot write metadata: {e}"))?;
        fs::write(&args.metadata, text + "\n")
            .map_err(|e| format!("cannot write {}: {e}", args.metadata))?;
    }
    if !args.output.is_empty() {
        fs::copy(&args.input, &args.output)
            .map_err(|e| format!("cannot write {}: {e}", args.output))?;
    }
    println!(
        "{} (team {}, bundle {}, {}, {}, expires {})",
        info.name,
        info.team_id,
        info.bundle_id,
        info.platform,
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
    use apple_profile::{fingerprint, plist_payload};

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
    fn extracts_the_plist_payload() {
        let data = profile("2030-01-01T00:00:00Z", "TEAM1234", "com.example.app", "");
        let payload = plist_payload(&data).unwrap();
        assert!(payload.starts_with(b"<?xml"));
        assert!(payload.ends_with(b"</plist>"));
        assert!(plist_payload(b"nothing").is_none());
    }

    #[test]
    fn accepts_a_matching_profile() {
        let info = Profile::inspect(
            &profile("2030-01-01T00:00:00Z", "TEAM1234", "com.example.app", ""),
            now(),
        )
        .unwrap();
        assert_eq!(info.team_id, "TEAM1234");
        assert_eq!(info.bundle_id, "com.example.app");
        assert_eq!(info.uuid, "0000-1111");
        validate(&info, "com.example.app", "TEAM1234", now(), 0, "app-store").unwrap();
    }

    #[test]
    fn rejects_expired_profiles() {
        let error = Profile::inspect(
            &profile("2020-01-01T00:00:00Z", "TEAM1234", "com.example.app", ""),
            now(),
        )
        .unwrap_err();
        assert!(error.contains("expired"), "{error}");
    }

    #[test]
    fn rejects_profiles_expiring_too_soon() {
        let info = Profile::inspect(
            &profile("2030-01-01T00:00:00Z", "TEAM1234", "com.example.app", ""),
            now(),
        )
        .unwrap();
        // 2030-01-01 is 1461 days after the fixed now.
        let error = validate(&info, "", "", now(), 2000, "").unwrap_err();
        assert!(error.contains("required"), "{error}");
        validate(&info, "", "", now(), 1000, "").unwrap();
    }

    #[test]
    fn rejects_other_bundles_or_teams() {
        let info = Profile::inspect(
            &profile("2030-01-01T00:00:00Z", "TEAM1234", "com.example.app", ""),
            now(),
        )
        .unwrap();
        assert!(validate(&info, "com.example.other", "TEAM1234", now(), 0, "")
            .unwrap_err()
            .contains("com.example.other"));
        assert!(validate(&info, "com.example.app", "OTHERTEAM", now(), 0, "")
            .unwrap_err()
            .contains("OTHERTEAM"));
    }

    #[test]
    fn rejects_non_profiles() {
        assert!(Profile::inspect(b"junk", now()).is_err());
    }

    #[test]
    fn matches_signing_certificates() {
        let info = Profile::inspect(&with_certificates(&[b"cert-one", b"cert-two"]), now()).unwrap();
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
        let info = Profile::inspect(&with_certificates(&[b"cert-one"]), now()).unwrap();
        let value = info.metadata(&[fingerprint(b"cert-one")]);
        assert_eq!(value["team_id"], "TEAM1234");
        assert_eq!(value["bundle_id"], "com.example.app");
        assert_eq!(value["platform"], "ios");
        assert_eq!(value["kind"], "app-store");
        assert_eq!(value["uuid"], "0000-1111");
        assert_eq!(value["expiration"], "2030-01-01T00:00:00Z");
        assert_eq!(value["matched_certificates"][0], fingerprint(b"cert-one"));
    }
}
