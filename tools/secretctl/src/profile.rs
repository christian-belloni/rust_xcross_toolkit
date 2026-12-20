//! Inspection of Apple provisioning profiles.
//!
//! A `.mobileprovision` is a CMS (PKCS#7) SignedData whose content is an XML
//! plist. Only the payload is needed, so it is located by its plist markers
//! instead of parsing the CMS envelope.

use std::time::SystemTime;

/// What a provisioning profile is for, read from its plist payload.
#[derive(Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub team_id: String,
    pub bundle_id: String,
    /// One of the kinds `apple_signing` knows: app-store, development, ad-hoc.
    pub kind: String,
    pub expiration: plist::Date,
    pub uuid: String,
}

impl Profile {
    /// The non-secret metadata stored next to the profile.
    pub fn metadata(&self) -> serde_json::Value {
        serde_json::json!({
            "name": self.name,
            "team_id": self.team_id,
            "bundle_id": self.bundle_id,
            "kind": self.kind,
            "expiration": self.expiration.to_xml_format(),
            "uuid": self.uuid,
        })
    }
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
        return Err(format!("{name} has expired"));
    }

    let team_id = dictionary
        .get("TeamIdentifier")
        .and_then(|value| value.as_array())
        .and_then(|teams| teams.first())
        .and_then(|value| value.as_string())
        .ok_or_else(|| format!("{name} has no TeamIdentifier"))?
        .to_string();

    let entitlements = dictionary
        .get("Entitlements")
        .and_then(|value| value.as_dictionary());
    let application = entitlements
        .and_then(|entitlements| entitlements.get("application-identifier"))
        .and_then(|value| value.as_string())
        .ok_or_else(|| format!("{name} has no application-identifier"))?;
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

    Ok(Profile {
        name,
        team_id,
        bundle_id,
        kind: kind.to_string(),
        expiration,
        uuid,
    })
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

    #[test]
    fn reads_the_profile_identity() {
        let info = inspect(&profile("2030-01-01T00:00:00Z", ""), now()).unwrap();
        assert_eq!(info.name, "Test Profile");
        assert_eq!(info.team_id, "TEAM1234");
        assert_eq!(info.bundle_id, "com.example.app");
        assert_eq!(info.kind, "app-store");
        assert_eq!(info.uuid, "0000-1111");
        let metadata = info.metadata();
        assert_eq!(metadata["bundle_id"], "com.example.app");
        assert_eq!(metadata["expiration"], "2030-01-01T00:00:00Z");
    }

    #[test]
    fn infers_the_profile_kind() {
        let development = "<key>Entitlements</key><dict>\
            <key>application-identifier</key><string>TEAM1234.com.example.app</string>\
            <key>get-task-allow</key><true/></dict>";
        // The extra Entitlements key comes after the default one, and plist
        // dictionaries keep the last value.
        let data = profile("2030-01-01T00:00:00Z", development);
        assert_eq!(inspect(&data, now()).unwrap().kind, "development");

        let ad_hoc = "<key>ProvisionedDevices</key><array><string>device</string></array>";
        let data = profile("2030-01-01T00:00:00Z", ad_hoc);
        assert_eq!(inspect(&data, now()).unwrap().kind, "ad-hoc");
    }

    #[test]
    fn rejects_expired_or_broken_profiles() {
        let error = inspect(&profile("2020-01-01T00:00:00Z", ""), now()).unwrap_err();
        assert!(error.contains("expired"), "{error}");
        assert!(inspect(b"junk", now()).is_err());
    }
}
