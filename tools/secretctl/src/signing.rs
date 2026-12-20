//! Local generation of Apple signing material.
//!
//! Creates the keypair and CSR that the App Store Connect API needs to issue a
//! certificate, self-signed certificates for hermetic tests, and the `.p12`
//! that pairs an issued certificate with its key.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use keystore_core::{
    Certificate, Entry, KeyStore, KeyStoreFormat, Password, PrivateKey,
};
use keystore_pkcs12::{Pkcs12Params, Pkcs12Store};
use rand::RngExt;
use rcgen::{
    CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, KeyPair,
    KeyUsagePurpose,
};

fn distinguished_name(common_name: &str) -> DistinguishedName {
    let mut name = DistinguishedName::new();
    name.push(DnType::CommonName, common_name);
    name
}

/// A certificate signing request and the key it belongs to (PEM).
///
/// The key must be kept: the certificate Apple issues from the CSR can only be
/// paired with it.
pub fn certificate_request(common_name: &str) -> Result<(String, String), String> {
    let key = KeyPair::generate().map_err(|e| e.to_string())?;
    let mut params = CertificateParams::default();
    params.distinguished_name = distinguished_name(common_name);
    let request = params.serialize_request(&key).map_err(|e| e.to_string())?;
    Ok((
        key.serialize_pem(),
        request.pem().map_err(|e| e.to_string())?,
    ))
}

/// A self-signed code-signing certificate for tests: (key PEM, certificate PEM).
pub fn self_signed(common_name: &str) -> Result<(String, String), String> {
    let key = KeyPair::generate().map_err(|e| e.to_string())?;
    let mut params = CertificateParams::new(Vec::<String>::new()).map_err(|e| e.to_string())?;
    params.distinguished_name = distinguished_name(common_name);
    params.is_ca = rcgen::IsCa::NoCa;
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::CodeSigning];
    let certificate = params.self_signed(&key).map_err(|e| e.to_string())?;
    Ok((key.serialize_pem(), certificate.pem()))
}

/// A random password for generated keystores (32 bytes, base64url).
pub fn random_password() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Pairs a PEM private key with its PEM certificate into a PKCS#12 bundle
/// protected by `password`.
pub fn pkcs12(key_pem: &str, certificate_pem: &str, password: &str) -> Result<Vec<u8>, String> {
    let key = keystore_core::pem::decode_first(key_pem, None)
        .map_err(|e| format!("invalid private key: {e}"))?;
    let certificate = keystore_core::pem::decode_first(certificate_pem, Some("CERTIFICATE"))
        .map_err(|e| format!("invalid certificate: {e}"))?;
    let mut store = KeyStore::new();
    store.insert(
        "signing",
        Entry::PrivateKey {
            key: PrivateKey(key),
            chain: vec![Certificate(certificate)],
        },
    );
    Pkcs12Store::with_params(&store, &Pkcs12Params::jdk_default())
        .and_then(|store| store.encode(&Password::new(password)))
        .map_err(|e| format!("cannot write the p12: {e}"))
}

/// The PEM key and certificate of the first key entry in a PKCS#12 bundle.
pub fn read_pkcs12(bytes: &[u8], password: &str) -> Result<(String, String), String> {
    let store = Pkcs12Store::parse(bytes, &Password::new(password))
        .map_err(|e| format!("cannot open the p12: {e}"))?;
    let view = store.to_key_store();
    let entry = view
        .values()
        .find_map(|entry| match entry {
            Entry::PrivateKey { key, chain } => Some((key, chain.first())),
            _ => None,
        })
        .ok_or_else(|| "the p12 has no private key".to_string())?;
    let certificate = entry
        .1
        .ok_or_else(|| "the p12 key has no certificate".to_string())?;
    Ok((
        keystore_core::pem::encode("PRIVATE KEY", &entry.0.0),
        keystore_core::pem::encode("CERTIFICATE", &certificate.0),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_certificate_requests() {
        let (key, csr) = certificate_request("Developer ID Application: Example").unwrap();
        assert!(key.contains("BEGIN PRIVATE KEY"), "{key}");
        assert!(csr.contains("BEGIN CERTIFICATE REQUEST"), "{csr}");
    }

    #[test]
    fn generates_self_signed_certificates() {
        let (key, certificate) = self_signed("Codesign Test").unwrap();
        assert!(key.contains("BEGIN PRIVATE KEY"), "{key}");
        assert!(certificate.contains("BEGIN CERTIFICATE"), "{certificate}");
    }

    #[test]
    fn passwords_are_unique() {
        let one = random_password();
        assert_ne!(one, random_password());
        assert!(one.len() >= 40, "{one}");
    }

    #[test]
    fn pairs_a_key_with_its_certificate() {
        let (key, certificate) = self_signed("Codesign Test").unwrap();
        let password = random_password();
        let bundle = pkcs12(&key, &certificate, &password).unwrap();

        let (read_key, read_certificate) = read_pkcs12(&bundle, &password).unwrap();
        assert!(read_key.contains("BEGIN PRIVATE KEY"), "{read_key}");
        assert!(read_certificate.contains("BEGIN CERTIFICATE"), "{read_certificate}");
        assert_eq!(
            keystore_core::pem::decode_first(&read_certificate, Some("CERTIFICATE")).unwrap(),
            keystore_core::pem::decode_first(&certificate, Some("CERTIFICATE")).unwrap()
        );

        let error = read_pkcs12(&bundle, "wrong").unwrap_err();
        assert!(error.contains("p12"), "{error}");
    }

    #[test]
    fn rejects_material_that_is_not_a_pair() {
        let error = pkcs12("junk", "junk", "password").unwrap_err();
        assert!(error.contains("private key"), "{error}");
    }
}
