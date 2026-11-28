//! Opt-in loopback import with certificate verification and isolated trust.
use super::{DownloadError, fetch_client_builder, fetch_with, parse_url};
use crate::subscription_store::{DisplayInterval, RefreshPolicy, SubscriptionStore};
use std::{
    fs,
    path::Path,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};
use ureq::tls::{Certificate, RootCerts, TlsConfig};

struct Server(Child);
impl Server {
    fn port(&mut self, directory: &Path) -> u16 {
        let deadline = Instant::now() + Duration::from_secs(12);
        loop {
            if let Ok(port) = fs::read_to_string(directory.join("port")) {
                return port.parse().unwrap();
            }
            assert!(
                self.0.try_wait().unwrap().is_none(),
                "TLS fixture exited before binding"
            );
            assert!(Instant::now() < deadline, "TLS fixture startup timed out");
            thread::sleep(Duration::from_millis(25));
        }
    }

    fn finish(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                assert!(
                    status.success(),
                    "TLS fixture did not serve an authenticated GET"
                );
                return;
            }
            assert!(Instant::now() < deadline, "TLS fixture shutdown timed out");
            thread::sleep(Duration::from_millis(25));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "requires local Python 3 and OpenSSL; no external requests"]
fn production_https_policy_imports_once_without_following_plaintext_redirects() {
    let temp = tempfile::tempdir().unwrap();
    let mut server = Server(
        Command::new("python3")
            .arg("-I")
            .arg("-c")
            .arg(include_str!("../../tests/fixtures/subscription_https.py"))
            .arg(temp.path())
            .spawn()
            .unwrap(),
    );
    let port = server.port(temp.path());
    const SECRET: &str = "fixture-only-marker";
    let url = parse_url(&format!("https://127.0.0.1:{port}/profile?token={SECRET}")).unwrap();
    let redirect = parse_url(&format!("https://127.0.0.1:{port}/redirect?token={SECRET}")).unwrap();

    // Preserve the actual production HTTPS/redirect policy. The fixture only
    // overrides transport roots, inherited proxies and the waiting budget.
    let fixture_agent = |tls| -> ureq::Agent {
        fetch_client_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(3)))
            .tls_config(tls)
            .build()
            .into()
    };
    let check_rejected = |result: Result<super::Download, DownloadError>| {
        let Err(error) = result else {
            panic!("expected a safe download error");
        };
        assert!(matches!(error, DownloadError::Request));
        assert_eq!(error.to_string(), "Could not download the subscription");
        assert!(!error.to_string().contains(SECRET));
    };
    let untrusted: ureq::Agent = fetch_client_builder()
        .proxy(None)
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .into();
    check_rejected(fetch_with(&untrusted, &url));

    let pem = fs::read(temp.path().join("ca.pem")).unwrap();
    let ca = Certificate::from_pem(&pem).unwrap();
    let trusted = fixture_agent(
        TlsConfig::builder()
            .root_certs(RootCerts::new_with_certs(&[ca]))
            .build(),
    );
    let download = fetch_with(&trusted, &url).unwrap();
    let yaml = "proxies: [{name: Fixture, type: direct}]\n";
    assert_eq!(download.yaml, yaml);
    assert_eq!(download.suggested_interval_minutes, Some(120));

    let mut store = SubscriptionStore::new(temp.path().join("subscriptions"));
    assert!(store.ids().unwrap().is_empty());
    let id = store
        .import(url.as_str(), download, RefreshPolicy::default())
        .unwrap();
    assert_eq!(store.read(id).unwrap().yaml(), yaml);
    let metadata = store.metadata(id).unwrap();
    assert_eq!(metadata.interval, Some(DisplayInterval::Provider(120)));
    assert!(store.ids().unwrap() == [id]);
    let path = store.record_path(id);
    let good = fs::read(&path).unwrap();

    check_rejected(fetch_with(&trusted, &redirect));
    fs::write(temp.path().join("done"), b"").unwrap();
    server.finish();
    assert_eq!(
        fs::read_to_string(temp.path().join("plain-accepts")).unwrap(),
        "0"
    );
    assert!(store.ids().unwrap() == [id]);
    assert_eq!(
        fs::read(path).unwrap(),
        good,
        "failed download changed a good record"
    );
}
