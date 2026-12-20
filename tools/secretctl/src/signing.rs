//! Local generation of Apple signing material.
//!
//! Creates the keypair and CSR that the App Store Connect API needs to issue a
//! certificate, and self-signed certificates for hermetic tests. Pairing an
//! issued certificate with its key into a `.p12` is the next step.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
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
}
