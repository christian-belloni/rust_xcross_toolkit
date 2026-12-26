//! HTTP agent construction with optional certificate pinning and trust-store
//! selection.

use std::path::Path;

/// Selects the TLS roots used by an agent.
///
/// A pinned certificate (from `--`/env) replaces all roots. Otherwise the
/// mode selects `platform` (the operating system trust store: macOS Keychain,
/// Windows certificate store, Linux system certificates) or `webpki` (the
/// compressed-in Mozilla roots, the default).
pub fn tls_config(
    pinned: Option<&Path>,
    roots: Option<&str>,
) -> Result<ureq::tls::TlsConfig, String> {
    if let Some(path) = pinned {
        let pem =
            std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let certificate = ureq::tls::Certificate::from_pem(&pem)
            .map_err(|e| format!("{} is not a PEM certificate: {e}", path.display()))?;
        return Ok(ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::new_with_certs(&[certificate]))
            .build());
    }
    match roots {
        None | Some("") | Some("webpki") => Ok(ureq::tls::TlsConfig::default()),
        Some("platform") | Some("system") => Ok(ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build()),
        Some(other) => Err(format!(
            "TLS roots must be 'platform' (or 'system') or 'webpki', not '{other}'"
        )),
    }
}

/// A `ureq` agent.
///
/// When `ca_variable` names a PEM certificate, that certificate replaces the
/// trust roots, pinning the server to it. Otherwise `roots_variable` selects
/// `platform` (the OS trust store) or `webpki` (the default).
pub fn agent(ca_variable: &str, roots_variable: &str) -> Result<ureq::Agent, String> {
    let mut config = ureq::Agent::config_builder()
        // Keep 4xx/5xx responses so their body can be reported.
        .http_status_as_error(false);
    let ca = std::env::var_os(ca_variable).map(std::path::PathBuf::from);
    let roots = std::env::var(roots_variable).ok();
    if ca.is_some() || roots.as_deref().is_some_and(|value| !value.is_empty()) {
        config = config.tls_config(tls_config(ca.as_deref(), roots.as_deref())?);
    }
    Ok(config.build().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_the_roots() {
        // Default is the compiled-in Mozilla roots.
        let config = tls_config(None, None).unwrap();
        assert!(matches!(config.root_certs(), ureq::tls::RootCerts::WebPki));

        let config = tls_config(None, Some("platform")).unwrap();
        assert!(matches!(
            config.root_certs(),
            ureq::tls::RootCerts::PlatformVerifier
        ));

        let config = tls_config(None, Some("system")).unwrap();
        assert!(matches!(
            config.root_certs(),
            ureq::tls::RootCerts::PlatformVerifier
        ));

        let error = tls_config(None, Some("nope")).unwrap_err();
        assert!(error.contains("nope"), "{error}");
    }

    #[test]
    fn a_pinned_certificate_replaces_the_roots() {
        let (_, certificate) = crate::signing::self_signed("CA Test").unwrap();
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("ca.pem");
        std::fs::write(&path, certificate).unwrap();

        let config = tls_config(Some(&path), Some("platform")).unwrap();
        assert!(matches!(config.root_certs(), ureq::tls::RootCerts::Specific(_)));

        let missing = directory.path().join("missing.pem");
        assert!(tls_config(Some(&missing), None).is_err());
    }
}
