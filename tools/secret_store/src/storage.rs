//! Encrypted blob storage for secret values.
//!
//! The server only ever stores ciphertext produced by `secretctl`. Backends
//! implement [`BlobStore`]: the filesystem first, S3 alongside.

use std::fs;
use std::path::{Component, Path, PathBuf};

#[cfg(unix)]
fn private(path: &Path, directory: bool) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if directory { 0o700 } else { 0o600 };
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .map_err(|e| format!("cannot restrict {}: {e}", path.display()))
}

#[cfg(not(unix))]
fn private(_path: &Path, _directory: bool) -> Result<(), String> {
    Ok(())
}

/// Storage for secret ciphertexts, addressed by `/`-separated keys.
pub trait BlobStore: Send + Sync {
    fn put(&self, key: &str, bytes: &[u8]) -> Result<(), String>;
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, String>;
    fn delete(&self, key: &str) -> Result<(), String>;
}

/// Rejects keys that could escape the storage root.
pub(crate) fn check_key(key: &str) -> Result<(), String> {
    let relative = Path::new(key);
    if relative.is_absolute() || relative.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(format!("invalid storage key: {key}"));
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct FilesystemStore {
    root: PathBuf,
}

impl FilesystemStore {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, String> {
        let root = root.into();
        fs::create_dir_all(&root)
            .map_err(|e| format!("cannot create {}: {e}", root.display()))?;
        private(&root, true)?;
        Ok(Self { root })
    }

    fn path(&self, key: &str) -> Result<PathBuf, String> {
        check_key(key)?;
        Ok(self.root.join(key))
    }
}

impl BlobStore for FilesystemStore {
    fn put(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self.path(key)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
            private(parent, true)?;
        }
        fs::write(&path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        private(&path, false)
    }

    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, String> {
        let path = self.path(key)?;
        match fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("cannot read {}: {e}", path.display())),
        }
    }

    fn delete(&self, key: &str) -> Result<(), String> {
        let path = self.path(key)?;
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("cannot remove {}: {e}", path.display())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_blobs() {
        let directory = tempfile::tempdir().unwrap();
        let store = FilesystemStore::new(directory.path().join("blobs")).unwrap();
        store.put("secrets/team:1/apple/1", b"ciphertext").unwrap();
        assert_eq!(
            store.get("secrets/team:1/apple/1").unwrap(),
            Some(b"ciphertext".to_vec())
        );
        store.delete("secrets/team:1/apple/1").unwrap();
        assert_eq!(store.get("secrets/team:1/apple/1").unwrap(), None);
    }

    #[cfg(unix)]
    #[test]
    fn keeps_blobs_private() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("blobs");
        let store = FilesystemStore::new(&root).unwrap();
        assert_eq!(fs::metadata(&root).unwrap().permissions().mode() & 0o777, 0o700);
        store.put("secrets/team:1/apple/1", b"ciphertext").unwrap();
        let file = root.join("secrets/team:1/apple/1");
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn rejects_escaping_keys() {
        let directory = tempfile::tempdir().unwrap();
        let store = FilesystemStore::new(directory.path()).unwrap();
        assert!(store.get("../outside").is_err());
        assert!(store.get("/absolute").is_err());
    }
}
