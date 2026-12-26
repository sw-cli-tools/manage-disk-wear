//! Real TLS handshakes on loopback with certificates issued here.
//! Every test gets its own temp directory.

use std::path::{Path, PathBuf};
use std::time::Duration;

use axum::Router;
use axum::routing::get;
use fleet_tls::issue::{CA_CERT, CA_KEY, ca, cert};
use fleet_tls::{TlsListener, client, server};

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fleet-tls-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("tmp dir created");
    dir
}

/// A CA in `dir/ca` and a certificate for node `node` in `dir`.
fn issue(dir: &Path, node: &str) -> (PathBuf, PathBuf) {
    ca(&dir.join("ca")).expect("CA created");
    cert(&dir.join("ca"), node, &["large12.lan".to_string()], dir).expect("certificate signed")
}

/// Serve "hello" over TLS on a loopback port; returns the port.
async fn serve(cert: &Path, key: &Path) -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("binds");
    let port = listener.local_addr().expect("addr").port();
    let tls = TlsListener::new(listener, server::config(cert, key).expect("server config"))
        .expect("listener");
    let app = Router::new().route("/", get(|| async { "hello" }));
    tokio::spawn(async move { axum::serve(tls, app).await });
    port
}

/// GET `url`, trusting `ca_file` (or the public CAs).
async fn fetch(url: String, ca_file: Option<PathBuf>) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(5))
            .tls_config(client::config(ca_file.as_deref())?)
            .build();
        let response = agent.get(&url).call().map_err(|e| e.to_string())?;
        response.into_string().map_err(|e| e.to_string())
    })
    .await
    .expect("joined")
}

#[tokio::test]
async fn a_client_that_trusts_the_fleet_ca_reaches_the_node() {
    let dir = tmp("ok");
    let (node_cert, node_key) = issue(&dir, "large12");
    let port = serve(&node_cert, &node_key).await;
    let fleet_ca = Some(dir.join("ca").join(CA_CERT));
    for host in ["127.0.0.1", "localhost"] {
        let body = fetch(format!("https://{host}:{port}/"), fleet_ca.clone()).await;
        assert_eq!(body.as_deref(), Ok("hello"), "{host}");
    }
}

#[tokio::test]
async fn other_trust_is_refused() {
    let dir = tmp("refused");
    let (node_cert, node_key) = issue(&dir, "large12");
    let port = serve(&node_cert, &node_key).await;
    let url = format!("https://127.0.0.1:{port}/");

    // The public CAs do not vouch for a fleet certificate.
    let public = fetch(url.clone(), None).await.expect_err("untrusted");
    assert!(
        public.to_lowercase().contains("certificate") || public.contains("UnknownIssuer"),
        "{public}"
    );

    // Neither does a different fleet's CA.
    let other = tmp("refused-other");
    ca(&other).expect("second CA");
    assert!(fetch(url.clone(), Some(other.join(CA_CERT))).await.is_err());

    // Plain HTTP to a TLS port gets nothing.
    assert!(
        fetch(format!("http://127.0.0.1:{port}/"), None)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_certificate_is_only_good_for_its_own_names() {
    let dir = tmp("names");
    ca(&dir.join("ca")).expect("CA created");
    // No loopback-reachable name is added by the caller; loopback
    // is always included, so reach it by a name that is not.
    let (node_cert, node_key) = cert(&dir.join("ca"), "max", &[], &dir).expect("signed");
    let port = serve(&node_cert, &node_key).await;
    let fleet_ca = Some(dir.join("ca").join(CA_CERT));
    assert!(
        fetch(format!("https://127.0.0.1:{port}/"), fleet_ca.clone())
            .await
            .is_ok()
    );
    // 127.0.0.2 is loopback too, but not a name on the certificate.
    let wrong = fetch(format!("https://127.0.0.2:{port}/"), fleet_ca).await;
    assert!(wrong.is_err(), "{wrong:?}");
}

#[test]
fn keys_are_private_and_never_overwritten() {
    let dir = tmp("files");
    let (ca_cert, ca_key) = ca(&dir).expect("CA created");
    assert_eq!(
        (ca_cert.clone(), ca_key.clone()),
        (dir.join(CA_CERT), dir.join(CA_KEY))
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| {
            std::fs::metadata(path)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777
        };
        assert_eq!(mode(&ca_key), 0o600);
        assert_eq!(mode(&ca_cert), 0o644);
    }
    let before = std::fs::read(&ca_key).expect("key");
    let again = ca(&dir).expect_err("refused");
    assert!(again.contains("already exists"), "{again}");
    assert_eq!(
        std::fs::read(&ca_key).expect("key"),
        before,
        "the key is untouched"
    );

    cert(&dir, "max", &[], &dir).expect("signed");
    let again = cert(&dir, "max", &[], &dir).expect_err("refused");
    assert!(again.contains("already exists"), "{again}");
    for name in ["", "../x", "a/b", ".hidden", "a b"] {
        assert!(cert(&dir, name, &[], &dir).is_err(), "{name:?}");
    }
    assert!(!dir.join("..").join("x.key").exists());
}

#[test]
fn bad_files_are_errors_not_panics() {
    let dir = tmp("bad");
    let (node_cert, node_key) = issue(&dir, "large12");
    std::fs::write(dir.join("empty.pem"), "").expect("written");
    std::fs::write(
        dir.join("junk.pem"),
        "-----BEGIN CERTIFICATE-----\nnot base64!\n-----END CERTIFICATE-----\n",
    )
    .expect("written");
    let missing = dir.join("missing.pem");

    for (cert_file, key_file) in [
        (missing.clone(), node_key.clone()),
        (node_cert.clone(), missing.clone()),
        (dir.join("empty.pem"), node_key.clone()),
        (dir.join("junk.pem"), node_key.clone()),
        (node_cert.clone(), node_cert.clone()),
        // A key that belongs to another certificate.
        (node_cert.clone(), dir.join("ca").join(CA_KEY)),
    ] {
        let why = server::config(&cert_file, &key_file).err();
        assert!(
            why.is_some(),
            "{} + {}",
            cert_file.display(),
            key_file.display()
        );
    }
    assert!(server::config(&node_cert, &node_key).is_ok());

    for ca_file in [missing, dir.join("empty.pem"), dir.join("junk.pem")] {
        assert!(
            client::config(Some(&ca_file)).is_err(),
            "{}",
            ca_file.display()
        );
    }
    assert!(client::config(None).is_ok());
    assert!(cert(&dir.join("no-ca-here"), "max", &[], &dir).is_err());
}
