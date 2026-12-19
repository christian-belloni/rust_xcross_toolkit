//! Validates a macOS provisioning profile and copies it when it is usable.
//!
//! A `.mobileprovision` is a CMS (PKCS#7) SignedData whose content is an XML
//! plist. Only the payload is needed, so it is located by its plist markers
//! instead of parsing the CMS envelope.

use std::env;
use std::fs;
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const USAGE: &str = "\
usage:
  profile_check --input <profile.mobileprovision> --output <validated.mobileprovision>
      [--bundle-id <id>] [--team-id <id>] [--now <epoch seconds>]";

#[derive(Default)]
struct Args {
    input: String,
    output: String,
    bundle_id: String,
    team_id: String,
    now: u64,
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
            other => return Err(format!("unknown argument: {other}")),
        }
        index += 2;
    }
    if args.input.is_empty() || args.output.is_empty() {
        return Err("--input and --output are required".to_string());
    }
    Ok(args)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

/// Returns the XML plist embedded in the CMS blob.
fn plist_payload(data: &[u8]) -> Option<&[u8]> {
    let start = find(data, b"<?xml")?;
    let end = find(&data[start..], b"</plist>")? + start + b"</plist>".len();
    Some(&data[start..end])
}

fn check(
    data: &[u8],
    bundle_id: &str,
    team_id: &str,
    now: SystemTime,
) -> Result<String, String> {
    let payload = plist_payload(data)
        .ok_or_else(|| "no plist payload found; not a provisioning profile".to_string())?;
    let value =
        plist::from_bytes::<plist::Value>(payload).map_err(|e| format!("cannot parse the profile: {e}"))?;
    let dictionary = value
        .as_dictionary()
        .ok_or_else(|| "the profile is not a dictionary".to_string())?;

    let name = dictionary
        .get("Name")
        .and_then(|value| value.as_string())
        .unwrap_or("unnamed profile");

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

    let team = dictionary
        .get("TeamIdentifier")
        .and_then(|value| value.as_array())
        .and_then(|teams| teams.first())
        .and_then(|value| value.as_string())
        .unwrap_or("");
    if !team_id.is_empty() && team != team_id {
        return Err(format!("{name} is for team {team}, not {team_id}"));
    }

    let application = dictionary
        .get("Entitlements")
        .and_then(|value| value.as_dictionary())
        .and_then(|entitlements| entitlements.get("application-identifier"))
        .and_then(|value| value.as_string())
        .unwrap_or("");
    if !bundle_id.is_empty() {
        let expected = format!("{team}.{bundle_id}");
        if application != expected {
            return Err(format!(
                "{name} is for {application}, not {expected}"
            ));
        }
    }

    Ok(format!(
        "{name} (team {team}, expires {})",
        expiration.to_xml_format()
    ))
}

fn run(args: &Args) -> Result<(), String> {
    let data = fs::read(&args.input).map_err(|e| format!("cannot read {}: {e}", args.input))?;
    let now = if args.now > 0 {
        UNIX_EPOCH + Duration::from_secs(args.now)
    } else {
        SystemTime::now()
    };
    let summary = check(&data, &args.bundle_id, &args.team_id, now)?;
    fs::copy(&args.input, &args.output)
        .map_err(|e| format!("cannot write {}: {e}", args.output))?;
    println!("{summary}");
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

    fn profile(expiration: &str, team: &str, bundle: &str) -> Vec<u8> {
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">
<plist version=\"1.0\"><dict>
<key>Name</key><string>Test Profile</string>
<key>ExpirationDate</key><date>{expiration}</date>
<key>TeamIdentifier</key><array><string>{team}</string></array>
<key>Entitlements</key><dict>
<key>application-identifier</key><string>{team}.{bundle}</string>
</dict>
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

    #[test]
    fn extracts_the_plist_payload() {
        let data = profile("2030-01-01T00:00:00Z", "TEAM1234", "com.example.app");
        let payload = plist_payload(&data).unwrap();
        assert!(payload.starts_with(b"<?xml"));
        assert!(payload.ends_with(b"</plist>"));
        assert!(plist_payload(b"nothing").is_none());
    }

    #[test]
    fn accepts_a_matching_profile() {
        let data = profile("2030-01-01T00:00:00Z", "TEAM1234", "com.example.app");
        let summary = check(&data, "com.example.app", "TEAM1234", now()).unwrap();
        assert!(summary.contains("Test Profile"), "{summary}");
    }

    #[test]
    fn rejects_expired_profiles() {
        let data = profile("2020-01-01T00:00:00Z", "TEAM1234", "com.example.app");
        let error = check(&data, "com.example.app", "TEAM1234", now()).unwrap_err();
        assert!(error.contains("expired"), "{error}");
    }

    #[test]
    fn rejects_other_bundles_or_teams() {
        let data = profile("2030-01-01T00:00:00Z", "TEAM1234", "com.example.app");
        assert!(check(&data, "com.example.other", "TEAM1234", now())
            .unwrap_err()
            .contains("com.example.other"));
        assert!(check(&data, "com.example.app", "OTHERTEAM", now())
            .unwrap_err()
            .contains("OTHERTEAM"));
    }

    #[test]
    fn rejects_non_profiles() {
        assert!(check(b"junk", "", "", now()).is_err());
    }
}
