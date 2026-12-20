//! Hybrid post-quantum envelopes for the secret store.
//!
//! Keys are wrapped with ML-KEM-768 and X25519: both shared secrets are fed
//! through HKDF-SHA256 and the result encrypts with AES-256-GCM. Identity
//! private keys are stored protected with Argon2id.

use std::fs;
use std::path::Path;

use aes_gcm::aead::consts::U12;
use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use hkdf::Hkdf;
use ml_kem::array::typenum::Unsigned;
use ml_kem::kem::{Ciphertext, Decapsulate, Encapsulate, Kem, KeyExport};
use ml_kem::{MlKem768, TryKeyInit};
use rand::Rng;
use sha2::{Digest, Sha256};
use x25519_dalek::{EphemeralSecret, PublicKey as X25519PublicKey, StaticSecret};
use zeroize::Zeroizing;

/// Envelope of a wrapped key: magic, version, ephemeral key, KEM ciphertext,
/// nonce and ciphertext.
pub const ENVELOPE_MAGIC: &[u8; 4] = b"SSK1";
/// Password-protected identity file: magic, salt, nonce and ciphertext.
pub const IDENTITY_MAGIC: &[u8; 4] = b"SSI1";

const VERSION: u8 = 1;
const NONCE_LEN: usize = 12;
const SALT_LEN: usize = 16;
const X25519_LEN: usize = 32;
const KEY_LEN: usize = 32;
const HKDF_INFO: &[u8] = b"secretctl hybrid kem v1";

// Argon2id parameters for identity files. They are recorded in each file so
// changing them keeps old identities readable.
const ARGON2_MEMORY_KIB: u32 = 64 * 1024;
const ARGON2_ITERATIONS: u32 = 3;
const ARGON2_PARALLELISM: u32 = 1;

type MlKemDk = <MlKem768 as Kem>::DecapsulationKey;
type MlKemEk = <MlKem768 as Kem>::EncapsulationKey;
type MlKemCt = Ciphertext<MlKem768>;

fn random_nonce() -> [u8; NONCE_LEN] {
    let mut nonce = [0u8; NONCE_LEN];
    rand::rng().fill_bytes(&mut nonce);
    nonce
}

fn cipher(key: &[u8; KEY_LEN]) -> Aes256Gcm {
    Aes256Gcm::new(key.into())
}

fn seal(key: &[u8; KEY_LEN], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let nonce = random_nonce();
    let encrypted = cipher(key)
        .encrypt(&Nonce::<U12>::from(nonce), plaintext)
        .map_err(|_| "encryption failed".to_string())?;
    Ok([nonce.as_slice(), &encrypted].concat())
}

fn open(key: &[u8; KEY_LEN], sealed: &[u8]) -> Result<Vec<u8>, String> {
    if sealed.len() < NONCE_LEN {
        return Err("sealed data is too short".to_string());
    }
    let (nonce, encrypted) = sealed.split_at(NONCE_LEN);
    cipher(key)
        .decrypt(&Nonce::<U12>::try_from(nonce).map_err(|_| "invalid nonce".to_string())?, encrypted)
        .map_err(|_| "decryption failed (wrong key or corrupted data)".to_string())
}

fn derive_key(x25519_shared: &[u8], mlkem_shared: &[u8]) -> Zeroizing<[u8; KEY_LEN]> {
    let mut input = Zeroizing::new(Vec::with_capacity(x25519_shared.len() + mlkem_shared.len()));
    input.extend_from_slice(x25519_shared);
    input.extend_from_slice(mlkem_shared);
    let hkdf = Hkdf::<Sha256>::new(None, &input);
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    hkdf.expand(HKDF_INFO, &mut *key)
        .expect("32 bytes is a valid HKDF output length");
    key
}

/// A recipient's public key bundle: X25519 public key then ML-KEM encapsulation key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicKey(Vec<u8>);

impl PublicKey {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if !bytes.starts_with(b"SSP1") {
            return Err("not a secret store public key".to_string());
        }
        let bytes = bytes[4..].to_vec();
        // The ML-KEM encapsulation key is validated when it is used.
        if bytes.len() < X25519_LEN {
            return Err("public key is too short".to_string());
        }
        Ok(Self(bytes))
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        [b"SSP1".as_slice(), &self.0].concat()
    }

    /// Hex SHA-256 of the key bundle, compared out of band.
    pub fn fingerprint(&self) -> String {
        Sha256::digest(&self.0)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn x25519(&self) -> Result<X25519PublicKey, String> {
        let bytes: [u8; X25519_LEN] = self.0[..X25519_LEN]
            .try_into()
            .map_err(|_| "invalid X25519 key".to_string())?;
        Ok(X25519PublicKey::from(bytes))
    }

    fn mlkem(&self) -> Result<MlKemEk, String> {
        MlKemEk::new_from_slice(&self.0[X25519_LEN..])
            .map_err(|_| "invalid ML-KEM encapsulation key".to_string())
    }
}

/// A local identity: X25519 secret key and ML-KEM decapsulation key.
pub struct Identity {
    x25519: StaticSecret,
    mlkem: MlKemDk,
}

impl Identity {
    pub fn generate() -> Self {
        let x25519 = StaticSecret::random_from_rng(&mut rand::rng());
        let (mlkem, _) = MlKem768::generate_keypair();
        Self { x25519, mlkem }
    }

    pub fn public_key(&self) -> PublicKey {
        let mut bytes = X25519PublicKey::from(&self.x25519).as_bytes().to_vec();
        bytes.extend_from_slice(self.mlkem.encapsulation_key().to_bytes().as_ref());
        PublicKey(bytes)
    }

    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let mut bytes = Zeroizing::new(self.x25519.to_bytes().to_vec());
        bytes.extend_from_slice(self.mlkem.to_bytes().as_ref());
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() <= X25519_LEN {
            return Err("identity is too short".to_string());
        }
        let x25519: [u8; X25519_LEN] = bytes[..X25519_LEN]
            .try_into()
            .map_err(|_| "invalid X25519 key".to_string())?;
        let mlkem = MlKemDk::new_from_slice(&bytes[X25519_LEN..])
            .map_err(|_| "invalid ML-KEM decapsulation key".to_string())?;
        Ok(Self {
            x25519: StaticSecret::from(x25519),
            mlkem,
        })
    }

    /// Writes the identity, encrypted with `password`, readable only by the
    /// owner.
    pub fn save(&self, path: &Path, password: &[u8]) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        let salt = {
            let mut salt = [0u8; SALT_LEN];
            rand::rng().fill_bytes(&mut salt);
            salt
        };
        let key = derive_password_key(
            password,
            &salt,
            ARGON2_MEMORY_KIB,
            ARGON2_ITERATIONS,
            ARGON2_PARALLELISM,
        )?;
        let sealed = seal(&key, &self.to_bytes())?;
        let mut contents = IDENTITY_MAGIC.to_vec();
        contents.push(VERSION);
        contents.extend_from_slice(&ARGON2_MEMORY_KIB.to_be_bytes());
        contents.extend_from_slice(&ARGON2_ITERATIONS.to_be_bytes());
        contents.extend_from_slice(&ARGON2_PARALLELISM.to_be_bytes());
        contents.extend_from_slice(&salt);
        contents.extend_from_slice(&sealed);
        write_private(path, &contents)
    }

    /// Reads an identity encrypted with `password`.
    pub fn load(path: &Path, password: &[u8]) -> Result<Self, String> {
        let contents = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        if !contents.starts_with(IDENTITY_MAGIC) {
            return Err(format!("{} is not a secret store identity", path.display()));
        }
        let header = &contents[IDENTITY_MAGIC.len()..];
        if header.len() < 1 + 12 + SALT_LEN {
            return Err("identity file is truncated".to_string());
        }
        if header[0] != VERSION {
            return Err(format!("unsupported identity version {}", header[0]));
        }
        let memory_kib = u32::from_be_bytes(header[1..5].try_into().expect("4 bytes"));
        let iterations = u32::from_be_bytes(header[5..9].try_into().expect("4 bytes"));
        let parallelism = u32::from_be_bytes(header[9..13].try_into().expect("4 bytes"));
        let (salt, sealed) = header[13..].split_at(SALT_LEN);
        let key = derive_password_key(password, salt, memory_kib, iterations, parallelism)?;
        // Keep the decrypted key material zeroized.
        let plaintext = Zeroizing::new(open(&key, sealed)?);
        Self::from_bytes(&plaintext)
    }
}

pub(crate) fn write_private(path: &Path, contents: &[u8]) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        file.write_all(contents)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))
    }
    #[cfg(not(unix))]
    {
        fs::write(path, contents).map_err(|e| format!("cannot write {}: {e}", path.display()))
    }
}

/// Encrypts `plaintext` with a 32-byte key (nonce prefixed to the output).
pub fn encrypt(key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let key = Zeroizing::new(
        <[u8; KEY_LEN]>::try_from(key)
            .map_err(|_| "the encryption key must be 32 bytes".to_string())?,
    );
    seal(&key, plaintext)
}

/// Decrypts data produced by [`encrypt`].
pub fn decrypt(key: &[u8], sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
    let key = Zeroizing::new(
        <[u8; KEY_LEN]>::try_from(key)
            .map_err(|_| "the encryption key must be 32 bytes".to_string())?,
    );
    Ok(Zeroizing::new(open(&key, sealed)?))
}

/// The key for one secret: HKDF of the team key with the secret name, so a
/// 96-bit random GCM nonce is never reused across different secrets.
pub fn secret_key(team_key: &[u8], name: &str) -> Zeroizing<[u8; KEY_LEN]> {
    let hkdf = Hkdf::<Sha256>::new(Some(b"secretctl secret key v1"), team_key);
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    hkdf.expand(name.as_bytes(), &mut *key)
        .expect("32 bytes is a valid HKDF output length");
    key
}

/// Hex SHA-256 of a team key, compared out of band so a substituted wrapped
/// key can be detected.
pub fn key_fingerprint(key: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"secretctl team key v1");
    hasher.update(key);
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Decrypts a secret stored before per-secret keys existed: the team key
/// itself was the encryption key.
pub fn decrypt_secret(
    team_key: &[u8],
    name: &str,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, String> {
    let key = secret_key(team_key, name);
    match decrypt(&key[..], sealed) {
        Ok(plaintext) => Ok(plaintext),
        Err(_) => decrypt(team_key, sealed),
    }
}

/// A fresh random 32-byte key.
pub fn random_key() -> Zeroizing<[u8; KEY_LEN]> {
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    rand::rng().fill_bytes(&mut *key);
    key
}

fn derive_password_key(
    password: &[u8],
    salt: &[u8],
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
) -> Result<Zeroizing<[u8; KEY_LEN]>, String> {
    let params = Params::new(memory_kib, iterations, parallelism, Some(KEY_LEN))
        .map_err(|e| format!("invalid Argon2 parameters: {e}"))?;
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password, salt, &mut *key)
        .map_err(|e| format!("cannot derive a key from the password: {e}"))?;
    Ok(key)
}

/// Wraps a 32-byte key for a recipient.
pub fn wrap(recipient: &PublicKey, key: &[u8]) -> Result<Vec<u8>, String> {
    let x25519 = recipient.x25519()?;
    let mlkem = recipient.mlkem()?;

    let ephemeral = EphemeralSecret::random_from_rng(&mut rand::rng());
    let ephemeral_public = X25519PublicKey::from(&ephemeral);
    let x25519_shared = ephemeral.diffie_hellman(&x25519);
    let (ciphertext, mlkem_shared) = mlkem.encapsulate();

    let derived = derive_key(x25519_shared.as_bytes(), mlkem_shared.as_ref());
    let sealed = seal(&derived, key)?;

    let mut envelope = [ENVELOPE_MAGIC.as_slice(), &[VERSION], ephemeral_public.as_bytes()].concat();
    envelope.extend_from_slice(ciphertext.as_ref());
    envelope.extend_from_slice(&sealed);
    Ok(envelope)
}

/// Unwraps a key wrapped for this identity.
pub fn unwrap(identity: &Identity, envelope: &[u8]) -> Result<Zeroizing<Vec<u8>>, String> {
    if !envelope.starts_with(ENVELOPE_MAGIC) {
        return Err("not a secret store envelope".to_string());
    }
    let version = envelope[ENVELOPE_MAGIC.len()];
    if version != VERSION {
        return Err(format!("unsupported envelope version {version}"));
    }
    let envelope = &envelope[ENVELOPE_MAGIC.len() + 1..];

    let ct_len = <MlKem768 as Kem>::CiphertextSize::USIZE;
    if envelope.len() < X25519_LEN + ct_len {
        return Err("envelope is truncated".to_string());
    }
    let (ephemeral, rest) = envelope.split_at(X25519_LEN);
    let (ciphertext, sealed) = rest.split_at(ct_len);

    let ephemeral: [u8; X25519_LEN] = ephemeral.try_into().map_err(|_| "invalid key".to_string())?;
    let ephemeral = X25519PublicKey::from(ephemeral);
    let x25519_shared = identity.x25519.diffie_hellman(&ephemeral);

    let ciphertext = MlKemCt::try_from(ciphertext)
        .map_err(|_| "invalid ML-KEM ciphertext".to_string())?;
    let mlkem_shared = identity.mlkem.decapsulate(&ciphertext);

    let derived = derive_key(x25519_shared.as_bytes(), mlkem_shared.as_ref());
    Ok(Zeroizing::new(open(&derived, sealed)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_and_unwraps_keys() {
        let identity = Identity::generate();
        let key = [42u8; 32];
        let envelope = wrap(&identity.public_key(), &key).unwrap();
        assert_eq!(&*unwrap(&identity, &envelope).unwrap(), &key);
    }

    #[test]
    fn another_identity_cannot_unwrap() {
        let identity = Identity::generate();
        let envelope = wrap(&identity.public_key(), &[1u8; 32]).unwrap();
        assert!(unwrap(&Identity::generate(), &envelope).is_err());
    }

    #[test]
    fn tampered_envelopes_fail() {
        let identity = Identity::generate();
        let mut envelope = wrap(&identity.public_key(), &[7u8; 32]).unwrap();
        let last = envelope.len() - 1;
        envelope[last] ^= 0xff;
        assert!(unwrap(&identity, &envelope).is_err());
        assert!(unwrap(&identity, b"nope").is_err());

        // The version byte is part of the format, not decoration.
        let mut envelope = wrap(&identity.public_key(), &[7u8; 32]).unwrap();
        envelope[ENVELOPE_MAGIC.len()] = VERSION + 1;
        let error = unwrap(&identity, &envelope).unwrap_err();
        assert!(error.contains("version"), "{error}");
    }

    #[test]
    fn saves_and_loads_identities() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("identity.key");
        let identity = Identity::generate();
        identity.save(&path, b"password").unwrap();

        let loaded = Identity::load(&path, b"password").unwrap();
        assert_eq!(identity.public_key(), loaded.public_key());
        assert!(Identity::load(&path, b"wrong password").is_err());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn derives_a_key_per_secret() {
        let team_key = [7u8; 32];
        let one = secret_key(&team_key, "apple/a.p12");
        let two = secret_key(&team_key, "apple/b.p12");
        assert_ne!(&*one, &*two);
        assert_eq!(&*one, &*secret_key(&team_key, "apple/a.p12"));
        let sealed = encrypt(&one[..], b"value").unwrap();
        assert_eq!(&*decrypt(&one[..], &sealed).unwrap(), b"value");
        assert!(decrypt(&two[..], &sealed).is_err());

        // Secrets written before per-secret keys still decrypt.
        let legacy = encrypt(&team_key, b"old").unwrap();
        assert_eq!(&*decrypt_secret(&team_key, "apple/a.p12", &legacy).unwrap(), b"old");
    }

    #[test]
    fn fingerprints_team_keys() {
        let one = key_fingerprint(&[1u8; 32]);
        assert_eq!(one.len(), 64);
        assert_eq!(one, key_fingerprint(&[1u8; 32]));
        assert_ne!(one, key_fingerprint(&[2u8; 32]));
    }

    #[test]
    fn public_keys_roundtrip() {
        let key = Identity::generate().public_key();
        assert_eq!(PublicKey::from_bytes(&key.to_bytes()).unwrap(), key);
        assert_eq!(key.fingerprint().len(), 64);
        assert!(PublicKey::from_bytes(b"nope").is_err());
    }
}
