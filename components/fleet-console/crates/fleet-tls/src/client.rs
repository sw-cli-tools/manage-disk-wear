//! Client side: what a hub trusts when it calls a node over TLS.

use std::path::Path;
use std::sync::Arc;

use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::PemObject;
use rustls::{ClientConfig, RootCertStore};

/// A client configuration. With a CA file, exactly the
/// certificates in it are trusted (the fleet CA); without one,
/// the public web CAs are.
pub fn config(ca_file: Option<&Path>) -> Result<Arc<ClientConfig>, String> {
    let mut roots = RootCertStore::empty();
    match ca_file {
        Some(path) => {
            let failed =
                |e: &dyn std::fmt::Display| format!("cannot read CA file {}: {e}", path.display());
            let certs = CertificateDer::pem_file_iter(path).map_err(|e| failed(&e))?;
            for cert in certs {
                let cert = cert.map_err(|e| failed(&e))?;
                roots.add(cert).map_err(|e| failed(&e))?;
            }
            if roots.is_empty() {
                return Err(format!("no certificate in CA file {}", path.display()));
            }
        }
        None => roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()),
    }
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("cannot set up TLS: {e}"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}
