//! Store upload planning and publishing.
//!
//! Phase 1 implements the hermetic `plan` subcommand: it validates the
//! artifact, hashes it and writes a diffable JSON upload plan. Publishing
//! subcommands are added per store.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::process::ExitCode;

use sha2::{Digest, Sha256};

const USAGE: &str = "usage: store_upload plan --store <play|appstore|windows> --artifact <file> --output <file> [--setting key=value]...";

const STORES: &[&str] = &["play", "appstore", "windows"];

const KINDS: &[(&str, &[&str])] = &[
    ("play", &["aab", "apk"]),
    ("appstore", &["ipa"]),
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
        return Err(format!(
            "{store} accepts {kinds:?}, got {kind} ({artifact})"
        ));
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

    let plan = serde_json::json!({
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("plan") {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    match plan(&args[1..]) {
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

    #[test]
    fn kinds_by_extension() {
        assert_eq!(artifact_kind("x.aab"), "aab");
        assert_eq!(artifact_kind("x.apk"), "apk");
        assert_eq!(artifact_kind("x.ipa"), "ipa");
        assert_eq!(artifact_kind("x.msixbundle"), "msixbundle");
        assert_eq!(artifact_kind("x.msix"), "msix");
        assert_eq!(artifact_kind("x.txt"), "unknown");
    }

    #[test]
    fn store_accepts_expected_kinds() {
        assert_eq!(allowed("play", KINDS), Some(&["aab", "apk"][..]));
        assert_eq!(allowed("appstore", KINDS), Some(&["ipa"][..]));
        assert_eq!(allowed("nope", KINDS), None);
    }

    #[test]
    fn settings_parse() {
        let settings =
            parse_settings(&["--setting".to_string(), "track=internal".to_string()]).unwrap();
        assert_eq!(settings.get("track").map(String::as_str), Some("internal"));
        assert!(parse_settings(&["nope".to_string()]).is_err());
    }
}
