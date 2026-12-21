//! Builds macOS disk images (.dmg) portably.
//!
//! This is the portable backend of the packaging toolchain's `dmg_pack`: it
//! stages the payload (plus the /Applications shortcut), writes an HFS+ image
//! with `fstool`, and wraps it in a compressed UDIF container with `udif`.
//! No hdiutil is involved, so it runs on any host.

use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fstool::analyze::plan_size;
use fstool::block::{create_image, CreateOpts};
use fstool::fs::hfs_plus::{FormatOpts, HfsPlus};
use fstool::fs::FilesystemFactory;
use fstool::repack::{populate_fs_from_source, Source};
use udif::{CompressionMethod, DmgBuilder};
use zip::ZipArchive;

const USAGE: &str = "\
usage:
  dmg_pack --archive <app.zip> --output <image.dmg> [--volume-name <name>]
  dmg_pack --payload-dir <dir> --output <image.dmg> [--volume-name <name>]
      [--work-dir <dir>]";

#[derive(Default)]
struct Args {
    archive: String,
    payload_dir: String,
    output: String,
    volume_name: String,
    work_dir: String,
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut args = Args {
        volume_name: "Install".to_string(),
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
            "--volume-name" => args.volume_name = value.clone(),
            "--work-dir" => args.work_dir = value.clone(),
            other => return Err(format!("unknown argument: {other}")),
        }
        index += 2;
    }
    if args.archive.is_empty() == args.payload_dir.is_empty() {
        return Err("pass exactly one of --archive or --payload-dir".to_string());
    }
    if args.output.is_empty() {
        return Err("--output is required".to_string());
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
    std::os::windows::fs::symlink_file(target, link)
        .map_err(|e| format!("cannot create symlink {}: {e}", link.display()))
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

fn extract(archive: &str, staging: &Path) -> Result<(), String> {
    // rules_apple can provide the bundle as a tree artifact instead of a zip.
    if Path::new(archive).is_dir() {
        let source = Path::new(archive);
        let name = source
            .file_name()
            .ok_or_else(|| format!("cannot name {archive}"))?;
        return copy_tree(source, &staging.join(name));
    }
    let file = fs::File::open(archive).map_err(|e| format!("cannot open {archive}: {e}"))?;
    let mut bundle =
        ZipArchive::new(file).map_err(|e| format!("{archive} is not a zip archive: {e}"))?;
    fs::create_dir_all(staging)
        .map_err(|e| format!("cannot create {}: {e}", staging.display()))?;

    let mut directory_modes = Vec::new();
    for index in 0..bundle.len() {
        let mut entry = bundle.by_index(index).map_err(|e| e.to_string())?;
        let name = entry
            .enclosed_name()
            .ok_or_else(|| format!("unsafe path in archive: {:?}", entry.name()))?;
        let destination = staging.join(&name);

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
            entry.read_to_string(&mut target).map_err(|e| e.to_string())?;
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

fn stage(payload: &Path, staging: &Path) -> Result<(), String> {
    copy_tree(payload, staging)?;
    symlink(Path::new("/Applications"), &staging.join("Applications"))?;
    Ok(())
}

fn create_hfs_image(staging: &Path, image: &Path, volume_name: &str) -> Result<(), String> {
    let source = Source::HostDir(staging.to_path_buf());
    let mut options = FormatOpts::default();
    options.volume_name = volume_name.to_string();

    // Size the volume from the tree so the writer never runs out of blocks.
    let mut plan = HfsPlus::size_plan(&options)
        .ok_or_else(|| "hfs+ image sizing is unavailable".to_string())?;
    let size = plan_size(&source, plan.as_mut()).map_err(|e| e.to_string())?;

    let mut device = create_image(image, size, &CreateOpts::default()).map_err(|e| e.to_string())?;
    let mut filesystem = HfsPlus::format(device.as_mut(), &options).map_err(|e| e.to_string())?;
    populate_fs_from_source(device.as_mut(), &mut filesystem, &source).map_err(|e| e.to_string())?;
    filesystem.flush(device.as_mut()).map_err(|e| e.to_string())?;
    device.sync().map_err(|e| e.to_string())?;
    Ok(())
}

fn create_dmg(image: &Path, output: &Path, volume_name: &str) -> Result<(), String> {
    let disk = fs::read(image).map_err(|e| format!("cannot read {}: {e}", image.display()))?;
    DmgBuilder::new()
        .compression(CompressionMethod::Zlib)
        .add_partition(volume_name, disk)
        .build(output)
        .map_err(|e| e.to_string())
}

fn run(args: &Args) -> Result<(), String> {
    let temporary;
    let work = if args.work_dir.is_empty() {
        temporary = Some(tempfile::tempdir().map_err(|e| e.to_string())?);
        temporary.as_ref().unwrap().path().to_path_buf()
    } else {
        temporary = None;
        fs::create_dir_all(&args.work_dir).map_err(|e| e.to_string())?;
        PathBuf::from(&args.work_dir)
    };
    let staging = work.join("staging");
    if !args.archive.is_empty() {
        extract(&args.archive, &staging)?;
        symlink(Path::new("/Applications"), &staging.join("Applications"))?;
    } else {
        stage(Path::new(&args.payload_dir), &staging)?;
    }

    let image = work.join("image.hfs");
    create_hfs_image(&staging, &image, &args.volume_name)?;
    let result = create_dmg(&image, Path::new(&args.output), &args.volume_name);
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_file(&image);
    result?;
    println!("Packaged {}", args.output);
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

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn parses_arguments() {
        let args = parse_args(&strings(&[
            "--payload-dir",
            "payload",
            "--output",
            "app.dmg",
            "--volume-name",
            "Hello",
        ]))
        .unwrap();
        assert_eq!(args.payload_dir, "payload");
        assert_eq!(args.output, "app.dmg");
        assert_eq!(args.volume_name, "Hello");
    }

    #[test]
    fn rejects_bad_arguments() {
        assert!(parse_args(&strings(&["--output", "x.dmg"])).is_err());
        assert!(parse_args(&strings(&[
            "--archive",
            "a.zip",
            "--payload-dir",
            "p",
            "--output",
            "x.dmg"
        ]))
        .is_err());
        assert!(parse_args(&strings(&["--payload-dir", "p"])).is_err());
    }

    #[test]
    fn extracts_a_directory_archive() {
        let work = tempfile::tempdir().unwrap();
        let app = work.path().join("Hello.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/MacOS/Hello"), b"binary").unwrap();

        let staging = work.path().join("staging");
        extract(app.to_str().unwrap(), &staging).unwrap();
        assert_eq!(
            std::fs::read(staging.join("Hello.app/Contents/MacOS/Hello")).unwrap(),
            b"binary"
        );
    }

    #[test]
    fn stages_payload_with_applications_link() {
        let work = tempfile::tempdir().unwrap();
        let payload = work.path().join("payload");
        std::fs::create_dir_all(payload.join("Hello.app/Contents/MacOS")).unwrap();
        std::fs::write(payload.join("Hello.app/Contents/MacOS/Hello"), b"binary").unwrap();

        let staging = work.path().join("staging");
        stage(&payload, &staging).unwrap();

        assert!(staging.join("Hello.app/Contents/MacOS/Hello").is_file());
        assert_eq!(
            std::fs::read_link(staging.join("Applications")).unwrap(),
            Path::new("/Applications")
        );
    }

    #[test]
    fn writes_a_mountable_hfs_image() {
        let work = tempfile::tempdir().unwrap();
        let staging = work.path().join("staging");
        std::fs::create_dir_all(staging.join("Hello.app")).unwrap();
        std::fs::write(staging.join("Hello.app/Hello"), b"binary").unwrap();
        symlink(Path::new("/Applications"), &staging.join("Applications")).unwrap();

        let image = work.path().join("image.hfs");
        create_hfs_image(&staging, &image, "Install").unwrap();

        // Read the volume back with the same library.
        let mut device = fstool::block::open_image(&image).unwrap();
        let filesystem = HfsPlus::open(device.as_mut()).unwrap();
        let entries = filesystem.list_path(device.as_mut(), "/").unwrap();
        let names: Vec<String> = entries.iter().map(|entry| entry.name.clone()).collect();
        assert!(names.contains(&"Hello.app".to_string()), "{names:?}");
        assert!(names.contains(&"Applications".to_string()), "{names:?}");
    }

    #[test]
    fn packages_into_the_work_dir() {
        let work = tempfile::tempdir().unwrap();
        let payload = work.path().join("payload");
        std::fs::create_dir_all(payload.join("Hello.app")).unwrap();
        std::fs::write(payload.join("Hello.app/Hello"), b"binary").unwrap();
        let output = work.path().join("out.dmg");
        let scratch = work.path().join("scratch");
        run(&Args {
            payload_dir: payload.to_str().unwrap().to_string(),
            output: output.to_str().unwrap().to_string(),
            volume_name: "Install".to_string(),
            work_dir: scratch.to_str().unwrap().to_string(),
            ..Default::default()
        })
        .unwrap();

        assert!(udif::check_dmg(&output));
        // The declared work directory is left in place and empty.
        assert!(scratch.is_dir());
        assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0);
    }

    #[test]
    fn writes_a_dmg() {
        let work = tempfile::tempdir().unwrap();
        let staging = work.path().join("staging");
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("Hello"), b"binary").unwrap();

        let image = work.path().join("image.hfs");
        create_hfs_image(&staging, &image, "Install").unwrap();
        let output = work.path().join("out.dmg");
        create_dmg(&image, &output, "Install").unwrap();

        assert!(udif::check_dmg(&output));
    }
}
