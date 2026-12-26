//! The private fleet CA: create it once, then sign one server
//! certificate per node. A hub trusts the CA certificate; so does
//! a browser once the CA certificate is imported into it.

use std::io::Write;
use std::path::{Path, PathBuf};

use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    KeyPair, KeyUsagePurpose,
};
use time::{Duration, OffsetDateTime};

/// File names of the CA inside its directory.
pub const CA_CERT: &str = "fleet-ca.crt";
/// The CA's private key: keep it on one machine.
pub const CA_KEY: &str = "fleet-ca.key";

/// Days a CA is valid (ten years).
const CA_DAYS: i64 = 3650;
/// Days a node certificate is valid. Apple platforms refuse
/// server certificates valid for more than 825 days.
const NODE_DAYS: i64 = 820;

/// Create a new fleet CA in `dir`: `fleet-ca.crt` and
/// `fleet-ca.key`. Refuses to replace an existing CA. Returns the
/// two paths.
pub fn ca(dir: &Path) -> Result<(PathBuf, PathBuf), String> {
    let failed = |e: rcgen::Error| format!("cannot create the fleet CA: {e}");
    let key = KeyPair::generate().map_err(failed)?;
    let mut params = CertificateParams::new(Vec::<String>::new()).map_err(failed)?;
    params.distinguished_name = DistinguishedName::new();
    params
        .distinguished_name
        .push(DnType::CommonName, "fleetctl fleet CA");
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let now = OffsetDateTime::now_utc();
    params.not_before = now - Duration::days(1);
    params.not_after = now + Duration::days(CA_DAYS);
    let cert = params.self_signed(&key).map_err(failed)?;
    write_pair(dir, CA_CERT, &cert.pem(), CA_KEY, &key.serialize_pem())
}

/// Sign a server certificate for node `name` with the CA in
/// `ca_dir`, valid for `hosts` (DNS names or IP addresses), the
/// node name, and loopback. Writes `<name>.crt` and `<name>.key`
/// into `out`; refuses to replace existing files.
pub fn cert(
    ca_dir: &Path,
    name: &str,
    hosts: &[String],
    out: &Path,
) -> Result<(PathBuf, PathBuf), String> {
    let plain = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !name.starts_with('.');
    if !plain {
        return Err(format!("node name {name:?} cannot be a file name"));
    }
    let read = |file: &str| {
        let path = ca_dir.join(file);
        std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))
    };
    let failed = |e: rcgen::Error| format!("cannot sign a certificate for {name}: {e}");
    let ca_key = KeyPair::from_pem(&read(CA_KEY)?).map_err(failed)?;
    let ca_cert = CertificateParams::from_ca_cert_pem(&read(CA_CERT)?)
        .and_then(|params| params.self_signed(&ca_key))
        .map_err(failed)?;

    let mut names = vec![name.to_string()];
    names.extend(hosts.iter().cloned());
    names.extend(["localhost", "127.0.0.1", "::1"].map(String::from));
    names.sort();
    names.dedup();
    let mut params = CertificateParams::new(names).map_err(failed)?;
    params.distinguished_name = DistinguishedName::new();
    params.distinguished_name.push(DnType::CommonName, name);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let now = OffsetDateTime::now_utc();
    params.not_before = now - Duration::days(1);
    params.not_after = now + Duration::days(NODE_DAYS);
    let key = KeyPair::generate().map_err(failed)?;
    let signed = params.signed_by(&key, &ca_cert, &ca_key).map_err(failed)?;
    write_pair(
        out,
        &format!("{name}.crt"),
        &signed.pem(),
        &format!("{name}.key"),
        &key.serialize_pem(),
    )
}

/// Write a certificate and its key as new files. Neither may
/// exist: a key is never overwritten. The key is readable by its
/// owner only.
fn write_pair(
    dir: &Path,
    cert_name: &str,
    cert_pem: &str,
    key_name: &str,
    key_pem: &str,
) -> Result<(PathBuf, PathBuf), String> {
    let (cert_path, key_path) = (dir.join(cert_name), dir.join(key_name));
    for path in [&cert_path, &key_path] {
        if path.exists() {
            return Err(format!(
                "{} already exists; not replacing it",
                path.display()
            ));
        }
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    for (path, pem, private) in [(&cert_path, cert_pem, false), (&key_path, key_pem, true)] {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, if private { 0o600 } else { 0o644 });
        #[cfg(not(unix))]
        let _ = private;
        options
            .open(path)
            .and_then(|mut file| file.write_all(pem.as_bytes()))
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    }
    Ok((cert_path, key_path))
}

/// `fleetctl tls ca`: create the fleet CA and say what to do with
/// it. Exit 0: created; 2: refused.
pub fn run_ca(out: &Path) -> i32 {
    match ca(out) {
        Ok((cert_path, key_path)) => {
            println!("fleet CA certificate: {}", cert_path.display());
            println!("fleet CA private key: {}", key_path.display());
            println!("Keep the key on this machine only. Copy the certificate to every hub");
            println!("([hub] ca_file) and import it into each browser that opens the console.");
            0
        }
        Err(why) => {
            eprintln!("fleetctl: {why}");
            2
        }
    }
}

/// `fleetctl tls cert`: sign one node's certificate and say what
/// to do with it. Exit 0: created; 2: refused.
pub fn run_cert(ca_dir: &Path, name: &str, hosts: &[String], out: &Path) -> i32 {
    match cert(ca_dir, name, hosts, out) {
        Ok((cert_path, key_path)) => {
            println!("certificate for {name}: {}", cert_path.display());
            println!("private key for {name}: {}", key_path.display());
            println!("Move both to {name} and name them in its config/node.toml:");
            println!("  [serve] tls_cert = \"...\" and tls_key = \"...\"");
            0
        }
        Err(why) => {
            eprintln!("fleetctl: {why}");
            2
        }
    }
}
