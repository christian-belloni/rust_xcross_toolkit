//! Extracts .app archives and assembles macOS installer packages portably.
//!
//! This is the portable backend of the packaging toolchain's `pkg_pack`:
//! `extract` unpacks the rules_apple archive into a payload directory, and
//! `assemble` writes a flat product archive (XAR with a BOM and an odc-cpio
//! payload) without pkgbuild/productbuild. Signing is a separate action of
//! the codesign wrapper.

use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use embala_pkg::{FileSpec, PkgSpec, ProductSpec};
use zip::ZipArchive;

const USAGE: &str = "\
usage:
  pkg_pack --archive <app.zip> --payload-dir <dir>
  pkg_pack --payload-dir <dir> --output <installer.pkg>
      [--identifier <id>] [--version <version>]
      [--install-location <path>] [--work-dir <dir>]";

#[derive(Default)]
struct Args {
    archive: String,
    payload_dir: String,
    output: String,
    identifier: String,
    version: String,
    install_location: String,
    work_dir: String,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        install_location: "/Applications".to_string(),
        ..Default::default()
    };
    let mut index = 0;
    while index < argv.len() {
        let flag = argv[index].as_str();
        let value = argv
            .get(index + 1)
            .ok_or_else(|| format!("{flag} needs a value"))?;
        match flag {
            "--archive" => args.archive = value.clone(),
            "--payload-dir" => args.payload_dir = value.clone(),
            "--output" => args.output = value.clone(),
            "--identifier" => args.identifier = value.clone(),
            "--version" => args.version = value.clone(),
            "--install-location" => args.install_location = value.clone(),
            "--work-dir" => args.work_dir = value.clone(),
            other => return Err(format!("unknown argument: {other}")),
        }
        index += 2;
    }
    if args.payload_dir.is_empty() {
        return Err("--payload-dir is required".to_string());
    }
    Ok(args)
}

#[cfg(unix)]
fn symlink(target: &Path, link: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(target, link)
        .map_err(|e| format!("cannot create symlink {}: {e}", link.display()))
}

#[cfg(windows)]
fn symlink(target: &Path, link: &Path) -> Result<(), String> {
    let result = if target.is_dir() {
        std::os::windows::fs::symlink_dir(target, link)
    } else {
        std::os::windows::fs::symlink_file(target, link)
    };
    result.map_err(|e| format!("cannot create symlink {}: {e}", link.display()))
}

fn set_mode(path: &Path, mode: u32) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
            .map_err(|e| format!("cannot chmod {}: {e}", path.display()))
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
        Ok(())
    }
}

fn extract(archive: &str, payload: &Path) -> Result<(), String> {
    // rules_apple can provide the bundle as a tree artifact instead of a zip.
    if Path::new(archive).is_dir() {
        let source = Path::new(archive);
        let name = source
            .file_name()
            .ok_or_else(|| format!("cannot name {archive}"))?;
        return copy_tree(source, &payload.join(name));
    }
    let file = fs::File::open(archive).map_err(|e| format!("cannot open {archive}: {e}"))?;
    let mut bundle =
        ZipArchive::new(file).map_err(|e| format!("{archive} is not a zip archive: {e}"))?;
    fs::create_dir_all(payload).map_err(|e| format!("cannot create {}: {e}", payload.display()))?;

    let mut directory_modes = Vec::new();
    for index in 0..bundle.len() {
        let mut entry = bundle.by_index(index).map_err(|e| e.to_string())?;
        let name = entry
            .enclosed_name()
            .ok_or_else(|| format!("unsafe path in archive: {:?}", entry.name()))?;
        let destination = payload.join(&name);

        if entry.is_dir() {
            fs::create_dir_all(&destination)
                .map_err(|e| format!("cannot create {}: {e}", destination.display()))?;
            if let Some(mode) = entry.unix_mode() {
                directory_modes.push((destination, mode & 0o777));
            }
            continue;
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }

        if entry.is_symlink() {
            let mut target = String::new();
            entry
                .read_to_string(&mut target)
                .map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&destination);
            symlink(Path::new(&target), &destination)?;
            continue;
        }

        let mut out = fs::File::create(&destination)
            .map_err(|e| format!("cannot create {}: {e}", destination.display()))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        drop(out);
        if let Some(mode) = entry.unix_mode() {
            set_mode(&destination, mode & 0o777)?;
        }
    }

    // Directory modes last: a read-only directory would block extraction.
    for (path, mode) in directory_modes.into_iter().rev() {
        set_mode(&path, mode)?;
    }
    Ok(())
}

fn copy_tree(source: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir_all(destination)
        .map_err(|e| format!("cannot create {}: {e}", destination.display()))?;
    let entries =
        fs::read_dir(source).map_err(|e| format!("cannot read {}: {e}", source.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let target = destination.join(entry.file_name());
        let metadata = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;

        if metadata.file_type().is_symlink() {
            let link = fs::read_link(&path).map_err(|e| e.to_string())?;
            if link.is_absolute() {
                // Sandboxes materialize inputs as absolute links; copy their
                // content (relative links are part of the bundle layout).
                let resolved = fs::canonicalize(&path).map_err(|e| e.to_string())?;
                if resolved.is_dir() {
                    copy_tree(&resolved, &target)?;
                } else {
                    fs::copy(&resolved, &target).map_err(|e| e.to_string())?;
                }
            } else {
                symlink(&link, &target)?;
            }
        } else if metadata.is_dir() {
            copy_tree(&path, &target)?;
        } else {
            fs::copy(&path, &target).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn payload_app(payload: &Path) -> Result<String, String> {
    let mut apps: Vec<String> = fs::read_dir(payload)
        .map_err(|e| format!("cannot read {}: {e}", payload.display()))?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.ends_with(".app"))
        .collect();
    apps.sort();
    apps.into_iter()
        .next()
        .ok_or_else(|| "no .app bundle found in the payload directory".to_string())
}

fn bundle_metadata(app: &Path) -> Result<(String, String), String> {
    let path = app.join("Contents").join("Info.plist");
    let value = plist::Value::from_file(&path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let dictionary = value
        .into_dictionary()
        .ok_or_else(|| format!("{} is not a dictionary", path.display()))?;
    let string = |key: &str| {
        dictionary
            .get(key)
            .and_then(|value| value.as_string())
            .unwrap_or("")
            .to_string()
    };
    let identifier = string("CFBundleIdentifier");
    let short_version = string("CFBundleShortVersionString");
    let version = if short_version.is_empty() {
        string("CFBundleVersion")
    } else {
        short_version
    };
    Ok((identifier, version))
}

fn assemble(args: &Args) -> Result<(), String> {
    let payload = Path::new(&args.payload_dir);
    let app = payload_app(payload)?;
    let (mut identifier, mut version) = (args.identifier.clone(), args.version.clone());
    if identifier.is_empty() || version.is_empty() {
        let (found_identifier, found_version) = bundle_metadata(&payload.join(&app))?;
        if identifier.is_empty() {
            identifier = found_identifier;
        }
        if version.is_empty() {
            version = found_version;
        }
    }
    if identifier.is_empty() {
        return Err("cannot determine the bundle identifier; pass --identifier".to_string());
    }
    if version.is_empty() {
        return Err("cannot determine the version; pass --version".to_string());
    }

    // embala ships symlinks verbatim, and sandboxed payload files are
    // symlinks: stage a materialized copy first.
    let temporary;
    let work = if args.work_dir.is_empty() {
        temporary = Some(tempfile::tempdir().map_err(|e| e.to_string())?);
        temporary.as_ref().unwrap().path().to_path_buf()
    } else {
        temporary = None;
        fs::create_dir_all(&args.work_dir).map_err(|e| e.to_string())?;
        PathBuf::from(&args.work_dir)
    };
    let staged = work.join("payload");
    copy_tree(payload, &staged)?;

    let bundle_name = app.trim_end_matches(".app").to_string();
    let product = ProductSpec {
        name: bundle_name.clone(),
        display_name: bundle_name,
        enable_user_home: false,
        components: vec![PkgSpec {
            name: "component".to_string(),
            identifier: identifier.clone(),
            version: version.clone(),
            install_location: args.install_location.clone(),
            files: vec![FileSpec {
                src: staged.clone(),
                dest: ".".to_string(),
                mode: None,
            }],
            directories: vec![],
            scripts: None,
        }],
    };

    let result = embala_pkg::build(&product, Path::new(&args.output));
    let _ = fs::remove_dir_all(&staged);
    result.map_err(|e| e.to_string())?;
    println!("Packaged {app}");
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

    let result = parse_args(&argv).and_then(|args| {
        if !args.archive.is_empty() {
            extract(&args.archive, Path::new(&args.payload_dir))
        } else if args.output.is_empty() {
            Err("--output is required when assembling a package".to_string())
        } else {
            assemble(&args)
        }
    });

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
    use std::io::Write;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn extracts_a_directory_archive() {
        let work = tempfile::tempdir().unwrap();
        let app = work.path().join("Hello.app");
        fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        fs::write(app.join("Contents/MacOS/Hello"), b"binary").unwrap();

        let payload = work.path().join("payload");
        extract(app.to_str().unwrap(), &payload).unwrap();
        assert_eq!(fs::read(payload.join("Hello.app/Contents/MacOS/Hello")).unwrap(), b"binary");
    }

    #[test]
    fn parses_extract_arguments() {
        let args = parse_args(&strings(&["--archive", "app.zip", "--payload-dir", "out"])).unwrap();
        assert_eq!(args.archive, "app.zip");
        assert_eq!(args.payload_dir, "out");
        assert_eq!(args.install_location, "/Applications");
    }

    #[test]
    fn parses_assemble_arguments() {
        let args = parse_args(&strings(&[
            "--payload-dir",
            "payload",
            "--output",
            "app.pkg",
            "--identifier",
            "com.example.app",
            "--version",
            "1.2.3",
            "--install-location",
            "/usr/local",
        ]))
        .unwrap();
        assert_eq!(args.output, "app.pkg");
        assert_eq!(args.identifier, "com.example.app");
        assert_eq!(args.version, "1.2.3");
        assert_eq!(args.install_location, "/usr/local");
    }

    #[test]
    fn rejects_bad_arguments() {
        assert!(parse_args(&strings(&["--payload-dir"])).is_err());
        assert!(parse_args(&strings(&["--bogus", "x"])).is_err());
        assert!(parse_args(&strings(&[])).is_err());
    }

    #[test]
    fn copy_tree_materializes_absolute_symlinks() {
        let work = tempfile::tempdir().unwrap();
        let source = work.path().join("src");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("real"), b"content").unwrap();
        symlink(&source.join("real"), &source.join("linked")).unwrap();

        let destination = work.path().join("dst");
        copy_tree(&source, &destination).unwrap();

        let copied = destination.join("linked");
        assert!(
            !fs::symlink_metadata(&copied)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read(&copied).unwrap(), b"content");
    }

    #[test]
    fn copy_tree_preserves_relative_symlinks() {
        let work = tempfile::tempdir().unwrap();
        let source = work.path().join("src");
        fs::create_dir_all(source.join("Versions").join("A")).unwrap();
        fs::write(source.join("Versions/A/lib"), b"x").unwrap();
        symlink(Path::new("A"), &source.join("Versions/Current")).unwrap();

        let destination = work.path().join("dst");
        copy_tree(&source, &destination).unwrap();

        let link = destination.join("Versions/Current");
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(fs::read_link(&link).unwrap(), Path::new("A"));
    }

    #[test]
    fn reads_bundle_metadata() {
        let work = tempfile::tempdir().unwrap();
        let contents = work.path().join("Hello.app").join("Contents");
        fs::create_dir_all(&contents).unwrap();
        let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.example.hello</string>
<key>CFBundleShortVersionString</key><string>1.2.3</string>
<key>CFBundleVersion</key><string>42</string>
</dict></plist>"#;
        fs::write(contents.join("Info.plist"), plist).unwrap();
        assert_eq!(
            bundle_metadata(&work.path().join("Hello.app")).unwrap(),
            ("com.example.hello".to_string(), "1.2.3".to_string())
        );
    }

    #[test]
    fn extracts_archive_with_modes_and_symlinks() {
        let work = tempfile::tempdir().unwrap();
        let archive_path = work.path().join("app.zip");
        {
            let file = fs::File::create(&archive_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let options: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default();
            writer.add_directory("Hello.app/", options).unwrap();
            writer
                .add_directory("Hello.app/Contents/", options)
                .unwrap();
            writer
                .start_file("Hello.app/Contents/Info.plist", options)
                .unwrap();
            writer.write_all(b"plist").unwrap();
            writer
                .add_symlink("Hello.app/Contents/Current", "Info.plist", options)
                .unwrap();
            writer.finish().unwrap();
        }

        let payload = work.path().join("payload");
        extract(archive_path.to_str().unwrap(), &payload).unwrap();

        assert_eq!(
            fs::read(payload.join("Hello.app/Contents/Info.plist")).unwrap(),
            b"plist"
        );
        assert!(
            fs::symlink_metadata(payload.join("Hello.app/Contents/Current"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }

    #[test]
    fn assembles_a_package() {
        let work = tempfile::tempdir().unwrap();
        let payload = work.path().join("payload");
        let contents = payload.join("Hello.app").join("Contents");
        fs::create_dir_all(contents.join("MacOS")).unwrap();
        let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.example.hello</string>
<key>CFBundleShortVersionString</key><string>1.2.3</string>
</dict></plist>"#;
        fs::write(contents.join("Info.plist"), plist).unwrap();
        fs::write(contents.join("MacOS/Hello"), b"\xcf\xfa\xed\xfe").unwrap();

        let output = work.path().join("Hello.pkg");
        let scratch = work.path().join("scratch");
        let args = Args {
            payload_dir: payload.to_str().unwrap().to_string(),
            output: output.to_str().unwrap().to_string(),
            install_location: "/Applications".to_string(),
            work_dir: scratch.to_str().unwrap().to_string(),
            ..Default::default()
        };
        assemble(&args).unwrap();

        // The declared work directory is left in place and empty.
        assert!(scratch.is_dir());
        assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);

        let bytes = fs::read(&output).unwrap();
        assert_eq!(&bytes[0..4], b"xar!");
        assert!(bytes.len() > 100);
    }
}
