//! Stored session credentials.
//!
//! The descriptor file keeps the server and email; the bearer token lives in
//! the platform keychain unless an explicit credentials file is used.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::client::Client;

const SERVICE: &str = "secretctl";

/// Where the bearer token is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreMode {
    /// Keychain when available, file otherwise.
    Auto,
    File,
    Keychain,
}

impl StoreMode {
    /// Resolves the mode: `SECRETCTL_CREDENTIAL_STORE` wins, and an explicit
    /// `--credentials` path defaults to the file.
    pub fn resolve(explicit_path: bool) -> Result<Self, String> {
        match std::env::var("SECRETCTL_CREDENTIAL_STORE").as_deref() {
            Ok("auto") | Err(_) => Ok(if explicit_path || !KeychainStore::available() {
                StoreMode::File
            } else {
                StoreMode::Auto
            }),
            Ok("file") => Ok(StoreMode::File),
            Ok("keychain") => Ok(StoreMode::Keychain),
            Ok(other) => Err(format!(
                "SECRETCTL_CREDENTIAL_STORE must be auto, file or keychain, not {other}"
            )),
        }
    }
}

/// A place to keep the bearer token.
pub trait TokenStore {
    fn get(&self, server: &str, email: &str) -> Result<Option<String>, String>;
    fn set(&self, server: &str, email: &str, token: &str) -> Result<(), String>;
    fn delete(&self, server: &str, email: &str) -> Result<(), String>;
}

fn account(server: &str, email: &str) -> String {
    format!("{server}|{email}")
}

/// The platform keychain (macOS Keychain, Windows Credential Manager or the
/// Linux Secret Service).
pub struct KeychainStore;

impl KeychainStore {
    pub fn available() -> bool {
        keyring::Entry::store_status().is_ok()
    }
}

impl TokenStore for KeychainStore {
    fn get(&self, server: &str, email: &str) -> Result<Option<String>, String> {
        let entry = keyring::Entry::new(SERVICE, &account(server, email))
            .map_err(|e| format!("cannot open the keychain: {e}"))?;
        match entry.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(format!("cannot read the keychain: {error}")),
        }
    }

    fn set(&self, server: &str, email: &str, token: &str) -> Result<(), String> {
        keyring::Entry::new(SERVICE, &account(server, email))
            .and_then(|entry| entry.set_password(token))
            .map_err(|e| format!("cannot write the keychain: {e}"))
    }

    fn delete(&self, server: &str, email: &str) -> Result<(), String> {
        let entry = match keyring::Entry::new(SERVICE, &account(server, email)) {
            Ok(entry) => entry,
            Err(error) => return Err(format!("cannot open the keychain: {error}")),
        };
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(format!("cannot delete the keychain entry: {error}")),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct CredentialFile {
    server: String,
    email: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    token: Option<String>,
}

/// A logged-in session.
pub struct Credentials {
    pub server: String,
    pub token: String,
    pub email: String,
}

fn write_file(path: &Path, file: &CredentialFile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let text = serde_json::to_string_pretty(file).map_err(|e| e.to_string())?;
    crate::crypto::write_private(path, text.as_bytes())
}

impl Credentials {
    pub fn load(path: &Path, mode: StoreMode) -> Result<Self, String> {
        Self::load_with(path, mode, &KeychainStore)
    }

    pub fn load_with(
        path: &Path,
        mode: StoreMode,
        tokens: &dyn TokenStore,
    ) -> Result<Self, String> {
        let text = fs::read_to_string(path).map_err(|e| {
            format!("cannot read {} (log in first): {e}", path.display())
        })?;
        let file: CredentialFile = serde_json::from_str(&text)
            .map_err(|e| format!("{} is invalid: {e}", path.display()))?;
        let CredentialFile {
            server,
            email,
            token,
        } = file;

        let token = match (token, mode) {
            (Some(token), StoreMode::File) => token,
            (Some(token), StoreMode::Keychain) => {
                tokens.set(&server, &email, &token)?;
                write_file(
                    path,
                    &CredentialFile {
                        server: server.clone(),
                        email: email.clone(),
                        token: None,
                    },
                )?;
                println!("Moved the token of {email} into the keychain");
                token
            }
            (Some(token), StoreMode::Auto) => {
                match tokens.set(&server, &email, &token) {
                    Ok(()) => {
                        write_file(
                            path,
                            &CredentialFile {
                                server: server.clone(),
                                email: email.clone(),
                                token: None,
                            },
                        )?;
                        println!("Moved the token of {email} into the keychain");
                    }
                    Err(error) => eprintln!(
                        "warning: keeping the token in {}: {error}",
                        path.display()
                    ),
                }
                token
            }
            (None, _) => tokens
                .get(&server, &email)?
                .ok_or_else(|| format!("no token for {email} in the keychain; log in again"))?,
        };

        Ok(Credentials {
            server,
            token,
            email,
        })
    }

    pub fn save(&self, path: &Path, mode: StoreMode) -> Result<(), String> {
        self.save_with(path, mode, &KeychainStore)
    }

    pub fn save_with(
        &self,
        path: &Path,
        mode: StoreMode,
        tokens: &dyn TokenStore,
    ) -> Result<(), String> {
        let mut token = Some(self.token.clone());
        match mode {
            StoreMode::File => {}
            StoreMode::Keychain => {
                tokens.set(&self.server, &self.email, &self.token)?;
                token = None;
            }
            StoreMode::Auto => match tokens.set(&self.server, &self.email, &self.token) {
                Ok(()) => token = None,
                Err(error) => eprintln!(
                    "warning: storing the token in {}: {error}",
                    path.display()
                ),
            },
        }
        write_file(
            path,
            &CredentialFile {
                server: self.server.clone(),
                email: self.email.clone(),
                token,
            },
        )
    }

    pub fn delete(path: &Path, mode: StoreMode) -> Result<(), String> {
        Self::delete_with(path, mode, &KeychainStore)
    }

    pub fn delete_with(
        path: &Path,
        _mode: StoreMode,
        tokens: &dyn TokenStore,
    ) -> Result<(), String> {
        if let Ok(text) = fs::read_to_string(path) {
            if let Ok(file) = serde_json::from_str::<CredentialFile>(&text) {
                if let Err(error) = tokens.delete(&file.server, &file.email) {
                    eprintln!("warning: {error}");
                }
            }
        }
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("cannot remove {}: {error}", path.display())),
        }
    }

    pub fn client(&self) -> Result<Client, String> {
        Client::new(&self.server, &self.token)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct MemoryStore {
        entries: Mutex<HashMap<(String, String), String>>,
        fail: bool,
    }

    impl TokenStore for MemoryStore {
        fn get(&self, server: &str, email: &str) -> Result<Option<String>, String> {
            Ok(self
                .entries
                .lock()
                .unwrap()
                .get(&(server.to_string(), email.to_string()))
                .cloned())
        }

        fn set(&self, server: &str, email: &str, token: &str) -> Result<(), String> {
            if self.fail {
                return Err("no keychain".to_string());
            }
            self.entries
                .lock()
                .unwrap()
                .insert((server.to_string(), email.to_string()), token.to_string());
            Ok(())
        }

        fn delete(&self, server: &str, email: &str) -> Result<(), String> {
            self.entries
                .lock()
                .unwrap()
                .remove(&(server.to_string(), email.to_string()));
            Ok(())
        }
    }

    fn credentials() -> Credentials {
        Credentials {
            server: "https://secrets.example.com".to_string(),
            token: "the-token".to_string(),
            email: "admin@example.com".to_string(),
        }
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn file_mode_roundtrips() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("credentials.json");
        let tokens = MemoryStore::default();
        credentials()
            .save_with(&path, StoreMode::File, &tokens)
            .unwrap();
        assert!(read(&path).contains("the-token"));
        let loaded = Credentials::load_with(&path, StoreMode::File, &tokens).unwrap();
        assert_eq!(loaded.token, "the-token");
        assert_eq!(loaded.email, "admin@example.com");
    }

    #[test]
    fn keychain_mode_keeps_the_token_out_of_the_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("credentials.json");
        let tokens = MemoryStore::default();
        credentials()
            .save_with(&path, StoreMode::Keychain, &tokens)
            .unwrap();
        assert!(!read(&path).contains("the-token"));
        assert_eq!(
            tokens
                .get("https://secrets.example.com", "admin@example.com")
                .unwrap(),
            Some("the-token".to_string())
        );

        let loaded = Credentials::load_with(&path, StoreMode::Keychain, &tokens).unwrap();
        assert_eq!(loaded.token, "the-token");

        Credentials::delete_with(&path, StoreMode::Keychain, &tokens).unwrap();
        assert!(!path.exists());
        assert_eq!(
            tokens
                .get("https://secrets.example.com", "admin@example.com")
                .unwrap(),
            None
        );
    }

    #[test]
    fn migrates_a_legacy_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("credentials.json");
        let tokens = MemoryStore::default();
        credentials()
            .save_with(&path, StoreMode::File, &tokens)
            .unwrap();

        let loaded = Credentials::load_with(&path, StoreMode::Keychain, &tokens).unwrap();
        assert_eq!(loaded.token, "the-token");
        assert!(!read(&path).contains("the-token"));
        assert_eq!(
            tokens
                .get("https://secrets.example.com", "admin@example.com")
                .unwrap(),
            Some("the-token".to_string())
        );
    }

    #[test]
    fn auto_mode_falls_back_to_the_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("credentials.json");
        let tokens = MemoryStore {
            fail: true,
            ..MemoryStore::default()
        };
        credentials()
            .save_with(&path, StoreMode::Auto, &tokens)
            .unwrap();
        assert!(read(&path).contains("the-token"));
        let loaded = Credentials::load_with(&path, StoreMode::Auto, &tokens).unwrap();
        assert_eq!(loaded.token, "the-token");
    }

    #[test]
    #[ignore = "touches the real platform keychain"]
    fn keychain_roundtrip() {
        let store = KeychainStore;
        let server = "https://keychain-test.invalid";
        let email = format!("test-{}", std::process::id());
        store.set(server, &email, "token").unwrap();
        assert_eq!(store.get(server, &email).unwrap(), Some("token".to_string()));
        store.delete(server, &email).unwrap();
        assert_eq!(store.get(server, &email).unwrap(), None);
    }

    #[test]
    fn resolves_the_mode() {
        assert_eq!(StoreMode::resolve(true).unwrap(), StoreMode::File);
        // The default path uses the keychain when the platform has one.
        let mode = StoreMode::resolve(false).unwrap();
        assert!(mode == StoreMode::Auto || mode == StoreMode::File, "{mode:?}");
    }
}
