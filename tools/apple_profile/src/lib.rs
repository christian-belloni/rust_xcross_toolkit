//! Inspection and validation of Apple provisioning profiles.
//!
//! A `.mobileprovision` (iOS) or `.provisionprofile` (macOS) is a CMS
//! (PKCS#7) SignedData whose content is an XML plist. Only the payload is
//! needed, so it is located by its plist markers instead of parsing the CMS
//! envelope.

use std::time::{Duration, SystemTime};

use sha2::{Digest, Sha256};

/// iOS profile kinds.
pub const IOS_KINDS: &[&str] = &["app-store", "development", "ad-hoc"];

/// macOS profile kinds.
pub const MACOS_KINDS: &[&str] = &["mac-app-store", "mac-development", "mac-direct"];

/// Every supported profile kind.
pub const KINDS: &[&str] = &[
    "app-store",
    "development",
    "ad-hoc",
    "mac-app-store",
    "mac-development",
    "mac-direct",
];

/// The file extension conventionally used for a profile kind: iOS profiles
/// are `.mobileprovision`, macOS profiles are `.provisionprofile`.
pub fn extension(kind: &str) -> &'static str {
    if MACOS_KINDS.contains(&kind) {
        ".provisionprofile"
    } else {
        ".mobileprovision"
    }
}

/// What a provisioning profile is for, read from its plist payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub team_id: String,
    pub bundle_id: String,
    /// `ios` or `macos`.
    pub platform: String,
    /// One of [`KINDS`].
    pub kind: String,
    pub expiration: plist::Date,
    pub uuid: String,
    pub provisions_all_devices: bool,
    pub certificates: Vec<Vec<u8>>,
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Returns the XML plist embedded in the CMS blob.
pub fn plist_payload(data: &[u8]) -> Option<&[u8]> {
    let start = find(data, b"<?xml")?;
    let end = find(&data[start..], b"</plist>")? + start + b"</plist>".len();
    Some(&data[start..end])
}

fn platform(dictionary: &plist::Dictionary) -> String {
    let platforms = dictionary.get("Platform").and_then(|value| value.as_array());
    for value in platforms.into_iter().flatten() {
        if let Some(text) = value.as_string() {
            let lower = text.to_lowercase();
            if lower.contains("osx") || lower.contains("mac") {
                return "macos".to_string();
            }
        }
    }
    "ios".to_string()
}

fn infer_kind(platform: &str, development: bool, devices: bool, provisions_all_devices: bool) -> &'static str {
    if platform == "macos" {
        if provisions_all_devices {
            "mac-direct"
        } else if development || devices {
            "mac-development"
        } else {
            "mac-app-store"
        }
    } else if development {
        "development"
    } else if devices {
        "ad-hoc"
    } else {
        "app-store"
    }
}

impl Profile {
    /// Validates a profile and reads its identity out of it.
    pub fn inspect(data: &[u8], now: SystemTime) -> Result<Profile, String> {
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
        let provisions_all_devices = dictionary
            .get("ProvisionsAllDevices")
            .and_then(|value| value.as_boolean())
            .unwrap_or(false);

        let platform = platform(dictionary);
        let kind = infer_kind(&platform, development, devices, provisions_all_devices);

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

        Ok(Profile {
            name,
            team_id,
            bundle_id,
            platform,
            kind: kind.to_string(),
            expiration,
            uuid,
            provisions_all_devices,
            certificates,
        })
    }

    /// The non-secret metadata stored next to the profile.
    pub fn metadata(&self, matched: &[String]) -> serde_json::Value {
        serde_json::json!({
            "name": self.name,
            "team_id": self.team_id,
            "bundle_id": self.bundle_id,
            "platform": self.platform,
            "kind": self.kind,
            "expiration": self.expiration.to_xml_format(),
            "uuid": self.uuid,
            "provisions_all_devices": self.provisions_all_devices,
            "certificates": self.certificates.iter().map(|certificate| fingerprint(certificate)).collect::<Vec<_>>(),
            "matched_certificates": matched,
        })
    }
}

/// Hex SHA-256 fingerprint of a DER certificate.
pub fn fingerprint(certificate: &[u8]) -> String {
    let digest = Sha256::digest(certificate);
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("sha256:{hex}")
}

/// Validates a profile against the expected bundle id, team id, kind and
/// remaining validity.
pub fn validate(
    profile: &Profile,
    bundle_id: &str,
    team_id: &str,
    now: SystemTime,
    min_days: u64,
    kind: &str,
) -> Result<(), String> {
    if !team_id.is_empty() && profile.team_id != team_id {
        return Err(format!(
            "{} is for team {}, not {team_id}",
            profile.name, profile.team_id
        ));
    }
    if !bundle_id.is_empty() && profile.bundle_id != bundle_id {
        return Err(format!(
            "{} is for {}, not {bundle_id}",
            profile.name, profile.bundle_id
        ));
    }
    if !kind.is_empty() && profile.kind != kind {
        return Err(format!(
            "{} is a {} profile, not {kind}",
            profile.name, profile.kind
        ));
    }
    if min_days > 0 {
        let remaining = SystemTime::from(profile.expiration)
            .duration_since(now)
            .unwrap_or_default();
        if remaining < Duration::from_secs(min_days * 24 * 60 * 60) {
            return Err(format!(
                "{} expires on {} ({} days left, {min_days} required)",
                profile.name,
                profile.expiration.to_xml_format(),
                remaining.as_secs() / (24 * 60 * 60)
            ));
        }
    }
    Ok(())
}

/// The fingerprints of the expected certificates the profile embeds.
pub fn match_certificates(
    profile: &Profile,
    expected: &[Vec<u8>],
) -> Result<Vec<String>, String> {
    let mut matched = Vec::new();
    for certificate in &profile.certificates {
        if expected.iter().any(|candidate| candidate == certificate) {
            let fingerprint = fingerprint(certificate);
            if !matched.contains(&fingerprint) {
                matched.push(fingerprint);
            }
        }
    }
    if !expected.is_empty() && matched.is_empty() {
        let profile_fingerprints: Vec<String> =
            profile.certificates.iter().map(|c| fingerprint(c)).collect();
        let wanted: Vec<String> = expected.iter().map(|c| fingerprint(c)).collect();
        return Err(format!(
            "{} does not contain a signing certificate (profile: [{}]; expected: [{}])",
            profile.name,
            profile_fingerprints.join(", "),
            wanted.join(", ")
        ));
    }
    Ok(matched)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;

    fn profile(expiration: &str, extra: &str) -> Vec<u8> {
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">
<plist version=\"1.0\"><dict>
<key>Name</key><string>Test Profile</string>
<key>UUID</key><string>0000-1111</string>
<key>ExpirationDate</key><date>{expiration}</date>
<key>TeamIdentifier</key><array><string>TEAM1234</string></array>
<key>Entitlements</key><dict>
<key>application-identifier</key><string>TEAM1234.com.example.app</string>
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

    fn parse(data: &[u8]) -> Profile {
        Profile::inspect(data, now()).unwrap()
    }

    #[test]
    fn extracts_the_plist_payload() {
        let data = profile("2030-01-01T00:00:00Z", "");
        let payload = plist_payload(&data).unwrap();
        assert!(payload.starts_with(b"<?xml"));
        assert!(payload.ends_with(b"</plist>"));
        assert!(plist_payload(b"nothing").is_none());
    }

    #[test]
    fn reads_the_profile_identity() {
        let info = parse(&profile("2030-01-01T00:00:00Z", ""));
        assert_eq!(info.name, "Test Profile");
        assert_eq!(info.team_id, "TEAM1234");
        assert_eq!(info.bundle_id, "com.example.app");
        assert_eq!(info.platform, "ios");
        assert_eq!(info.kind, "app-store");
        assert_eq!(info.uuid, "0000-1111");
        assert!(!info.provisions_all_devices);

        let metadata = info.metadata(&[]);
        assert_eq!(metadata["bundle_id"], "com.example.app");
        assert_eq!(metadata["platform"], "ios");
        assert_eq!(metadata["kind"], "app-store");
        assert_eq!(metadata["expiration"], "2030-01-01T00:00:00Z");
        assert_eq!(metadata["provisions_all_devices"], false);
        assert_eq!(metadata["certificates"], serde_json::json!([]));
    }

    #[test]
    fn infers_the_ios_profile_kind() {
        let development = "<key>Entitlements</key><dict>\
            <key>application-identifier</key><string>TEAM1234.com.example.app</string>\
            <key>get-task-allow</key><true/></dict>";
        let data = profile("2030-01-01T00:00:00Z", development);
        assert_eq!(parse(&data).kind, "development");

        let ad_hoc = "<key>ProvisionedDevices</key><array><string>device</string></array>";
        let data = profile("2030-01-01T00:00:00Z", ad_hoc);
        assert_eq!(parse(&data).kind, "ad-hoc");
    }

    #[test]
    fn infers_the_macos_profile_kind() {
        let platform = "<key>Platform</key><array><string>OSX</string></array>";

        let info = parse(&profile("2030-01-01T00:00:00Z", platform));
        assert_eq!(info.platform, "macos");
        assert_eq!(info.kind, "mac-app-store");

        let development = format!("{platform}<key>ProvisionedDevices</key><array><string>device</string></array>");
        let info = parse(&profile("2030-01-01T00:00:00Z", &development));
        assert_eq!(info.kind, "mac-development");
        assert_eq!(info.platform, "macos");

        let direct = format!("{platform}<key>ProvisionsAllDevices</key><true/>");
        let info = parse(&profile("2030-01-01T00:00:00Z", &direct));
        assert_eq!(info.kind, "mac-direct");
        assert!(info.provisions_all_devices);
        assert_eq!(info.metadata(&[])["provisions_all_devices"], true);
    }

    #[test]
    fn extensions_follow_the_platform() {
        assert_eq!(extension("app-store"), ".mobileprovision");
        assert_eq!(extension("development"), ".mobileprovision");
        assert_eq!(extension("ad-hoc"), ".mobileprovision");
        assert_eq!(extension("mac-app-store"), ".provisionprofile");
        assert_eq!(extension("mac-development"), ".provisionprofile");
        assert_eq!(extension("mac-direct"), ".provisionprofile");
    }

    #[test]
    fn rejects_expired_or_broken_profiles() {
        let error = Profile::inspect(&profile("2020-01-01T00:00:00Z", ""), now()).unwrap_err();
        assert!(error.contains("expired"), "{error}");
        assert!(Profile::inspect(b"junk", now()).is_err());
    }

    #[test]
    fn rejects_profiles_expiring_too_soon() {
        let info = parse(&profile("2030-01-01T00:00:00Z", ""));
        // 2030-01-01 is 1461 days after the fixed now.
        let error = validate(&info, "", "", now(), 2000, "").unwrap_err();
        assert!(error.contains("required"), "{error}");
        validate(&info, "", "", now(), 1000, "").unwrap();
    }

    #[test]
    fn rejects_other_bundles_teams_or_kinds() {
        let info = parse(&profile("2030-01-01T00:00:00Z", ""));
        assert!(validate(&info, "com.example.other", "TEAM1234", now(), 0, "")
            .unwrap_err()
            .contains("com.example.other"));
        assert!(validate(&info, "com.example.app", "OTHERTEAM", now(), 0, "")
            .unwrap_err()
            .contains("OTHERTEAM"));
        assert!(validate(&info, "com.example.app", "TEAM1234", now(), 0, "development")
            .unwrap_err()
            .contains("development"));
        validate(&info, "com.example.app", "TEAM1234", now(), 0, "app-store").unwrap();
    }

    fn with_certificates(certificates: &[&[u8]]) -> Vec<u8> {
        let mut extra = String::from("<key>DeveloperCertificates</key><array>");
        for certificate in certificates {
            extra.push_str(&format!(
                "<data>{}</data>",
                base64(certificate)
            ));
        }
        extra.push_str("</array>");
        profile("2030-01-01T00:00:00Z", &extra)
    }

    fn base64(data: &[u8]) -> String {
        const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in data.chunks(3) {
            let b0 = chunk[0] as u32;
            let b1 = *chunk.get(1).unwrap_or(&0) as u32;
            let b2 = *chunk.get(2).unwrap_or(&0) as u32;
            let triple = (b0 << 16) | (b1 << 8) | b2;
            out.push(ALPHABET[(triple >> 18) as usize & 0x3f] as char);
            out.push(ALPHABET[(triple >> 12) as usize & 0x3f] as char);
            out.push(if chunk.len() > 1 { ALPHABET[(triple >> 6) as usize & 0x3f] as char } else { '=' });
            out.push(if chunk.len() > 2 { ALPHABET[triple as usize & 0x3f] as char } else { '=' });
        }
        out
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
        let metadata = info.metadata(&[fingerprint(b"cert-one")]);
        assert_eq!(metadata["matched_certificates"][0], fingerprint(b"cert-one"));
        assert_eq!(metadata["certificates"].as_array().unwrap().len(), 2);
    }
}
