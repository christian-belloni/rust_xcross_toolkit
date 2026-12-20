//! HTTP agent construction with optional certificate pinning.

/// A `ureq` agent. When `variable` names a PEM certificate, that certificate
/// replaces the system roots, pinning the server to it.
pub fn agent(variable: &str) -> Result<ureq::Agent, String> {
    let mut config = ureq::Agent::config_builder()
        // Keep 4xx/5xx responses so their body can be reported.
        .http_status_as_error(false);
    if let Some(path) = std::env::var_os(variable) {
        let path = std::path::Path::new(&path);
        let pem =
            std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let certificate = ureq::tls::Certificate::from_pem(&pem)
            .map_err(|e| format!("{} is not a PEM certificate: {e}", path.display()))?;
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::new_with_certs(&[certificate]))
            .build();
        config = config.tls_config(tls);
    }
    Ok(config.build().into())
}
