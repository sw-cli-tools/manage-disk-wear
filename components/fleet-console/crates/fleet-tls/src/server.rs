//! Server side: a rustls configuration from PEM files.

use std::path::Path;
use std::sync::Arc;

use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};

/// A loaded server configuration, shared by every connection.
pub type ServerTls = Arc<ServerConfig>;

/// Load a certificate chain and its private key. HTTP/1.1 only:
/// the terminal's WebSocket upgrade needs it.
pub fn config(cert: &Path, key: &Path) -> Result<ServerTls, String> {
    let chain = CertificateDer::pem_file_iter(cert)
        .and_then(|certs| certs.collect::<Result<Vec<_>, _>>())
        .map_err(|e| format!("cannot read TLS certificate {}: {e}", cert.display()))?;
    if chain.is_empty() {
        return Err(format!("no certificate in {}", cert.display()));
    }
    let key_der = PrivateKeyDer::from_pem_file(key)
        .map_err(|e| format!("cannot read TLS key {}: {e}", key.display()))?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("cannot set up TLS: {e}"))?
        .with_no_client_auth()
        .with_single_cert(chain, key_der)
        .map_err(|e| {
            format!(
                "TLS certificate {} and key {} do not fit: {e}",
                cert.display(),
                key.display()
            )
        })?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

/// The last second (Unix time) at which the first certificate in
/// the PEM file `cert` is valid.
pub fn not_after(cert: &Path) -> Result<i64, String> {
    let unreadable = |why: String| format!("cannot read TLS certificate {}: {why}", cert.display());
    let first = CertificateDer::pem_file_iter(cert)
        .map_err(|e| unreadable(e.to_string()))?
        .next()
        .ok_or_else(|| format!("no certificate in {}", cert.display()))?
        .map_err(|e| unreadable(e.to_string()))?;
    let (_, parsed) =
        x509_parser::parse_x509_certificate(&first).map_err(|e| unreadable(e.to_string()))?;
    Ok(parsed.validity().not_after.timestamp())
}
