#![cfg(target_os = "linux")]

use meow_paw::{
    app::{
        Desktop, EngineStatus, GROUP_PROBE_TARGET_LIMIT, ProviderRefreshOutcome, ProxyProbeStatus,
        Snapshot,
    },
    engine::controller::Origin,
};
use std::{
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

const PROBE_URL: &str = "https://example.invalid/check";
const STALE_URL: &str = "https://example.invalid/stale";
static REQUEST_LOG: Mutex<()> = Mutex::new(());

fn wait_for(desktop: &Desktop, predicate: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let snapshot = desktop.snapshot();
        assert!(
            !matches!(snapshot.engine, EngineStatus::Error(_)),
            "{snapshot:?}"
        );
        if predicate(&snapshot) {
            return snapshot;
        }
        assert!(Instant::now() < deadline, "timed out: {snapshot:?}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn requests(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join("requests"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

fn wait_for_request(dir: &Path, needle: &str) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !requests(dir).iter().any(|line| line.contains(needle)) {
        assert!(
            Instant::now() < deadline,
            "missing {needle}: {:?}",
            requests(dir)
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.to_str().unwrap().replace('\'', "'\\''"))
}

fn setup_fixture(dir: &Path) -> (Desktop, PathBuf) {
    let binary = dir.join("fake-meow");
    let executable = std::env::current_exe().unwrap();
    // The managed launcher performs two preflight invocations before the actual child.
    let script = format!(
        "#!/bin/sh\nconfig=\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    -t) exit 0 ;;\n    -f) shift; config=$1 ;;\n  esac\n  shift\ndone\nPAW_FAKE_CONFIG=\"$config\" PAW_FAKE_DIR={} exec {} --ignored --exact fake_controller_child\n",
        shell_quote(dir),
        shell_quote(&executable)
    );
    fs::write(&binary, script).unwrap();
    fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
    let profile = dir.join("fixture.yaml");
    fs::write(&profile, "mode: direct\nrules: ['MATCH,DIRECT']\n").unwrap();
    let desktop = Desktop::with_mixed_port(binary, 0).unwrap();
    (desktop, profile)
}

#[test]
fn known_cold_geoip_keeps_the_owner_starting_until_both_listeners_are_ready() {
    for geoip in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let (desktop, profile) = setup_fixture(dir.path());
        if geoip {
            fs::write(
                &profile,
                "mode: rule\nrules: ['GEOIP,CN,DIRECT', 'MATCH,DIRECT']\n",
            )
            .unwrap();
        }
        fs::write(dir.path().join("delay-before-listen"), "7").unwrap();
        desktop.start(profile).unwrap();
        if geoip {
            let started = wait_for(&desktop, |snapshot| {
                matches!(snapshot.engine, EngineStatus::Running { .. })
            });
            assert!(matches!(started.engine, EngineStatus::Running { .. }));
            desktop.stop();
            wait_for(&desktop, |snapshot| {
                matches!(snapshot.engine, EngineStatus::Stopped)
            });
        } else {
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                let state = desktop.snapshot().engine;
                assert!(
                    !matches!(state, EngineStatus::Running { .. }),
                    "ordinary starts may not inherit the cold burst budget: {state:?}",
                );
                if let EngineStatus::Error(message) = state {
                    assert!(message.contains("6 s startup budget"), "{message}");
                    break;
                }
                assert!(Instant::now() < deadline, "normal timeout never reported");
                thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

#[test]
fn an_unresponsive_inventory_read_does_not_own_the_stop_path() {
    let dir = tempfile::tempdir().unwrap();
    let (desktop, profile) = setup_fixture(dir.path());
    fs::write(dir.path().join("hold-inventory-read"), "held").unwrap();
    desktop.start(profile).unwrap();
    wait_for_request(dir.path(), "GET /providers/proxies ");
    let start = Instant::now();
    desktop.stop();
    let stopped = wait_for(&desktop, |s| s.stop_result == Some(true));
    eprintln!("held inventory Stop completed in {:?}", start.elapsed());
    assert!(matches!(stopped.engine, EngineStatus::Stopped));
    assert!(stopped.inventory.is_none());
    assert!(stopped.connections.is_none());
    assert!(stopped.traffic.is_none());
    assert!(
        start.elapsed() < Duration::from_millis(1_500),
        "stop waited for the held telemetry read: {:?}",
        start.elapsed(),
    );
}

#[test]
fn manual_subscription_refresh_applies_current_disk_commit_to_the_owned_controller() {
    use meow_paw::{
        app::{PendingSubscriptionRefresh, SubscriptionRefreshOutcome},
        engine::controller::RoutingMode,
        subscription::Download,
        subscription_store::SubscriptionStore,
    };

    fn outcome(pending: PendingSubscriptionRefresh) -> SubscriptionRefreshOutcome {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(value) = pending.try_outcome() {
                return value;
            }
            assert!(Instant::now() < deadline, "manual refresh not acknowledged");
            thread::sleep(Duration::from_millis(10));
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let (desktop, _) = setup_fixture(dir.path());
    let mut store = SubscriptionStore::new(dir.path().join("subscriptions"));
    let download = |mode| Download {
        user_info: None,
        yaml: format!(
            "mode: {mode}\nproxies: [{{name: Local, type: direct}}]\nrules: ['MATCH,DIRECT']\n"
        ),
        suggested_interval_minutes: None,
        suggested_name: None,
        web_page_url: None,
    };
    let active = store
        .import(
            "https://example.test/current",
            download("direct"),
            Default::default(),
        )
        .unwrap();
    let inactive = store
        .import(
            "https://example.test/inactive",
            download("direct"),
            Default::default(),
        )
        .unwrap();
    let active_path = store.record_path(active);
    desktop
        .start_subscription(
            SubscriptionStore::new(dir.path().join("subscriptions")),
            active,
        )
        .unwrap();
    let started = wait_for(&desktop, |s| {
        matches!(s.engine, EngineStatus::Running { .. })
    });
    let EngineStatus::Running { mixed_port } = started.engine else {
        unreachable!()
    };

    assert!(
        desktop
            .subscription_refresh_target(&store.record_path(inactive))
            .is_none()
    );
    let unchanged = store.read(inactive).unwrap();
    store
        .commit_refresh(inactive, &unchanged, download("rule"))
        .unwrap();
    assert_eq!(desktop.snapshot().probe_epoch, started.probe_epoch);
    assert_eq!(desktop.snapshot().profile.as_ref(), Some(&active_path));
    assert!(
        !requests(dir.path())
            .iter()
            .any(|line| line.starts_with("PUT /configs "))
    );

    fs::write(dir.path().join("accept-subscription-reload"), "").unwrap();
    let target = desktop.subscription_refresh_target(&active_path).unwrap();
    let prior = store.read(active).unwrap();
    let saved = store
        .commit_refresh(active, &prior, download("global"))
        .unwrap();
    assert!(store.read(active).unwrap().yaml().contains("mode: global"));
    assert_eq!(
        outcome(desktop.apply_refreshed_subscription(target, saved).unwrap()),
        SubscriptionRefreshOutcome::Applied
    );
    let applied = desktop.snapshot();
    assert!(
        matches!(applied.engine, EngineStatus::Running { mixed_port: port } if port == mixed_port)
    );
    assert_eq!(applied.probe_epoch, started.probe_epoch + 1);
    assert_eq!(applied.mode, Some(RoutingMode::Global));
    assert_eq!(applied.profile.as_ref(), Some(&active_path));

    fs::write(dir.path().join("reject-subscription-reload"), "").unwrap();
    let target = desktop.subscription_refresh_target(&active_path).unwrap();
    let prior = store.read(active).unwrap();
    let saved = store
        .commit_refresh(active, &prior, download("rule"))
        .unwrap();
    assert_eq!(
        outcome(desktop.apply_refreshed_subscription(target, saved).unwrap()),
        SubscriptionRefreshOutcome::NotApplied
    );
    let rejected = desktop.snapshot();
    assert_eq!(rejected.mode, Some(RoutingMode::Global));
    assert_eq!(rejected.probe_epoch, applied.probe_epoch);
    assert_eq!(rejected.profile.as_ref(), Some(&active_path));
    assert!(!rejected.apply_pending());
    assert!(store.read(active).unwrap().yaml().contains("mode: rule"));
    assert_eq!(
        requests(dir.path())
            .iter()
            .filter(|line| line.starts_with("PUT /configs "))
            .count(),
        2
    );
    desktop.stop();
    wait_for(&desktop, |s| s.stop_result == Some(true));
}

#[test]
fn a_sample_already_read_before_apply_cannot_repopulate_the_new_profile() {
    let dir = tempfile::tempdir().unwrap();
    let (desktop, profile) = setup_fixture(dir.path());
    let before = dir.path().join("old-sample-entered");
    let after = dir.path().join("new-sample-entered");
    let replacement = dir.path().join("after.yaml");
    fs::write(&replacement, "mode: direct\nrules: ['MATCH,DIRECT']\n").unwrap();
    fs::write(dir.path().join("sample-during-reload"), "enabled").unwrap();
    desktop.start(profile).unwrap();
    let old = wait_for(&desktop, |s| {
        before.exists() && matches!(s.engine, EngineStatus::Running { .. })
    });
    let start = Instant::now();
    desktop.apply_profile(replacement.clone()).unwrap();
    let applied = wait_for(&desktop, |s| {
        s.profile.as_deref() == Some(replacement.as_path()) && !s.apply_pending()
    });
    assert_ne!(applied.probe_epoch, old.probe_epoch);
    assert!(applied.action_error.is_none());
    assert!(
        start.elapsed() < Duration::from_millis(1_500),
        "apply waited for the held telemetry read: {:?}",
        start.elapsed(),
    );
    assert_eq!(
        requests(dir.path())
            .iter()
            .filter(|line| line.starts_with("GET /providers/proxies "))
            .count(),
        1,
        "only one read can own a sample buffer until the old read retires"
    );

    // When the new request reaches the server, the owner has already
    // handled the old reply. Fresh data remains gated so it cannot mask
    // a stale publication that briefly overwrites the new profile.
    fs::write(dir.path().join("release-old-sample"), "go").unwrap();
    let held = wait_for(&desktop, |_| after.exists());
    assert!(held.inventory.is_none());
    assert!(held.connections.is_none());

    fs::write(dir.path().join("release-new-sample"), "go").unwrap();
    let fresh = wait_for(&desktop, |s| s.inventory.is_some());
    let inventory = fresh.inventory.unwrap();
    assert!(inventory.providers.contains_key("NewSample"));
    assert!(!inventory.providers.contains_key("OldSample"));
    assert!(!fresh.inventory_stale);
    assert_eq!(fresh.probe_epoch, applied.probe_epoch);
    desktop.stop();
    wait_for(&desktop, |s| s.stop_result == Some(true));
}

#[test]
fn provider_batch_is_explicit_serial_partial_and_session_fenced() {
    let dir = tempfile::tempdir().unwrap();
    let (desktop, profile) = setup_fixture(dir.path());
    fs::write(dir.path().join("provider-batch"), "enabled").unwrap();
    desktop.start(profile.clone()).unwrap();
    let epoch = wait_for(&desktop, |s| {
        matches!(s.engine, EngineStatus::Running { .. }) && s.inventory.is_some()
    })
    .probe_epoch;
    assert!(
        desktop
            .refresh_all_http_providers(epoch.wrapping_sub(1))
            .is_err()
    );
    assert!(
        !requests(dir.path())
            .iter()
            .any(|line| line.starts_with("PUT "))
    );
    desktop.refresh_all_http_providers(epoch).unwrap();
    wait_for_request(dir.path(), "PUT /providers/proxies/A%20HTTP ");
    assert!(desktop.refresh_provider(epoch, "B".into()).is_err());
    desktop.apply_profile(profile.clone()).unwrap();
    wait_for(&desktop, |s| {
        s.action_error
            .as_deref()
            .is_some_and(|e| e.contains("provider refresh is still finishing"))
    });
    assert!(
        !requests(dir.path())
            .iter()
            .any(|line| line.contains("PUT /providers/proxies/B "))
    );
    fs::write(dir.path().join("release-helpers"), "go").unwrap();
    let done = wait_for(&desktop, |s| {
        s.provider_batch.as_ref().is_some_and(|job| !job.active())
    });
    assert_eq!(done.probe_epoch, epoch);
    let results = done.provider_batch.unwrap().results;
    assert_eq!(results.len(), 2);
    assert_eq!(results["A HTTP"], ProviderRefreshOutcome::Refreshed);
    assert_eq!(results["B"], ProviderRefreshOutcome::Failed);
    let writes: Vec<_> = requests(dir.path())
        .into_iter()
        .filter(|line| line.starts_with("PUT "))
        .collect();
    assert_eq!(
        writes,
        [
            "PUT /providers/proxies/A%20HTTP HTTP/1.1",
            "PUT /providers/proxies/B HTTP/1.1"
        ]
    );

    fs::remove_file(dir.path().join("release-helpers")).unwrap();
    desktop.refresh_all_http_providers(epoch).unwrap();
    wait_for(&desktop, |s| {
        s.refreshing_provider.as_deref() == Some("A HTTP")
    });
    desktop.stop();
    let stopped = wait_for(&desktop, |s| matches!(s.engine, EngineStatus::Stopped));
    assert!(stopped.provider_batch.is_none());
    assert!(desktop.refresh_all_http_providers(epoch).is_err());
    assert_eq!(
        requests(dir.path())
            .iter()
            .filter(|line| line.contains("PUT /providers/proxies/B "))
            .count(),
        1
    );
}

#[test]
fn uncertain_provider_write_fences_refresh_and_apply_until_fresh_controller() {
    let dir = tempfile::tempdir().unwrap();
    let (desktop, profile) = setup_fixture(dir.path());
    fs::write(dir.path().join("provider-batch"), "enabled").unwrap();
    fs::write(dir.path().join("disconnect-provider"), "enabled").unwrap();
    desktop.start(profile.clone()).unwrap();
    let epoch = wait_for(&desktop, |s| {
        matches!(s.engine, EngineStatus::Running { .. }) && s.inventory.is_some()
    })
    .probe_epoch;
    desktop.refresh_all_http_providers(epoch).unwrap();
    let fenced = wait_for(&desktop, |s| s.provider_refresh_uncertain);
    assert!(dir.path().join("server-write-still-running").exists());
    assert!(!dir.path().join("server-write-finished").exists());
    let job = fenced.provider_batch.unwrap();
    assert!(!job.active());
    assert_eq!(job.results["A HTTP"], ProviderRefreshOutcome::Unknown);
    assert_eq!(job.results["B"], ProviderRefreshOutcome::NotAttempted);
    for error in [
        desktop.refresh_provider(epoch, "B".into()).unwrap_err(),
        desktop.refresh_all_http_providers(epoch).unwrap_err(),
        desktop.apply_profile(profile.clone()).unwrap_err(),
    ] {
        assert!(
            error.to_string().contains("Stop Meow and start it again"),
            "{error}"
        );
    }
    assert!(
        !requests(dir.path())
            .iter()
            .any(|line| line.contains("PUT /providers/proxies/B "))
    );
    assert!(
        !requests(dir.path())
            .iter()
            .any(|line| line.starts_with("PUT /configs"))
    );
    let stop = Instant::now();
    desktop.stop();
    let stopped = wait_for(&desktop, |s| matches!(s.engine, EngineStatus::Stopped));
    assert!(stop.elapsed() < Duration::from_secs(4));
    assert!(!dir.path().join("server-write-finished").exists());
    assert!(!stopped.provider_refresh_uncertain);
    fs::remove_file(dir.path().join("disconnect-provider")).unwrap();
    fs::write(dir.path().join("release-helpers"), "go").unwrap();
    desktop.start(profile).unwrap();
    let next = wait_for(&desktop, |s| {
        matches!(s.engine, EngineStatus::Running { .. }) && s.inventory.is_some()
    })
    .probe_epoch;
    assert_ne!(next, epoch);
    assert!(desktop.refresh_all_http_providers(epoch).is_err());
    desktop.refresh_all_http_providers(next).unwrap();
    let resumed = wait_for(&desktop, |s| {
        s.provider_batch.as_ref().is_some_and(|job| !job.active())
    });
    assert!(!resumed.provider_refresh_uncertain);
    assert_eq!(
        resumed.provider_batch.unwrap().results["A HTTP"],
        ProviderRefreshOutcome::Refreshed
    );
    assert_eq!(
        requests(dir.path())
            .iter()
            .filter(|line| line.contains("PUT /providers/proxies/B "))
            .count(),
        1
    );
}

#[test]
fn explicit_group_comparison_uses_bounded_unambiguous_requests_and_ignores_stale_results() {
    let dir = tempfile::tempdir().unwrap();
    let (desktop, profile) = setup_fixture(dir.path());
    // Comparison tests require a confirmed Rule or Global controller mode.
    fs::write(&profile, "mode: rule\nrules: ['MATCH,DIRECT']\n").unwrap();
    fs::write(dir.path().join("probe-rule-mode"), "enabled").unwrap();
    desktop.start(profile).unwrap();
    let started = wait_for(&desktop, |s| {
        matches!(s.engine, EngineStatus::Running { .. }) && s.inventory.is_some()
    });
    let epoch = started.probe_epoch;

    // Preparation rejects the whole oversized group before any delay is dispatched.
    let error = desktop
        .compare_group(epoch, "Large", PROBE_URL)
        .unwrap_err();
    assert!(error.to_string().contains("TooManyTargets"), "{error}");
    assert!(
        !requests(dir.path())
            .iter()
            .any(|line| line.contains("/delay?") || line.contains("/healthcheck?"))
    );

    desktop.compare_group(epoch, "Root", PROBE_URL).unwrap();
    let completed = wait_for(&desktop, |s| {
        s.group_probe.as_ref().is_some_and(|g| !g.active)
    });
    let comparison = completed.group_probe.unwrap();
    assert!(!comparison.interrupted);
    let rows = comparison.results.rows();
    assert_eq!(rows.len(), 4);
    assert_eq!(
        rows.iter()
            .map(|(target, status)| (target.name.as_str(), &target.origin, status.clone()))
            .collect::<Vec<_>>(),
        vec![
            (
                "Alpha",
                &Origin::Local,
                Some(ProxyProbeStatus::Measured(17))
            ),
            (
                "Provider Only",
                &Origin::Provider("Feed".into()),
                Some(ProxyProbeStatus::Measured(29))
            ),
            (
                "Failure",
                &Origin::Local,
                Some(ProxyProbeStatus::Unavailable)
            ),
            ("Zero", &Origin::Local, Some(ProxyProbeStatus::Unavailable)),
        ]
    );

    // Hold the first request, invalidate its run, then deliver its late response.
    desktop.compare_group(epoch, "Root", STALE_URL).unwrap();
    wait_for_request(dir.path(), "example.invalid%2Fstale");
    // Give the worker time to dispatch another request if it violates the
    // one-in-flight bound, while the controller still holds the first reply.
    thread::sleep(Duration::from_millis(350));
    let held = desktop.snapshot();
    let held_rows = held.group_probe.as_ref().unwrap().results.rows();
    assert_eq!(held_rows[0].1, Some(ProxyProbeStatus::Running));
    assert!(held_rows[1..].iter().all(|(_, status)| status.is_none()));
    assert_eq!(
        requests(dir.path())
            .iter()
            .filter(|line| line.contains("/delay?") || line.contains("/healthcheck?"))
            .count(),
        5
    );
    desktop.invalidate_group_probe();
    fs::write(dir.path().join("release"), "go").unwrap();
    let after_stale = wait_for(&desktop, |s| !s.probe_busy && s.group_probe.is_none());
    assert_eq!(after_stale.probe_epoch, epoch);
    desktop.compare_group(epoch, "Root", PROBE_URL).unwrap();
    let again = wait_for(&desktop, |s| {
        s.group_probe.as_ref().is_some_and(|g| !g.active)
    });
    assert_eq!(
        again.group_probe.unwrap().results.rows()[0].1,
        Some(ProxyProbeStatus::Measured(17))
    );
    drop(desktop);

    let lines = requests(dir.path());
    let delay: Vec<_> = lines
        .iter()
        .filter(|line| line.contains("/delay?") || line.contains("/healthcheck?"))
        .collect();
    assert_eq!(delay.len(), 9, "{delay:?}");
    let paths: Vec<_> = delay
        .iter()
        .map(|line| line.split_whitespace().nth(1).unwrap())
        .collect();
    for chunk in [&paths[..4], &paths[5..]] {
        assert!(chunk[0].starts_with("/proxies/Alpha/delay?"), "{chunk:?}");
        assert!(
            chunk[1].starts_with("/providers/proxies/Feed/Provider%20Only/healthcheck?"),
            "{chunk:?}"
        );
        assert!(chunk[2].starts_with("/proxies/Failure/delay?"), "{chunk:?}");
        assert!(chunk[3].starts_with("/proxies/Zero/delay?"), "{chunk:?}");
    }
    assert!(paths[4].starts_with("/proxies/Alpha/delay?"));
    for (index, path) in paths.iter().enumerate() {
        let url = url::Url::parse(&format!("http://127.0.0.1{path}")).unwrap();
        let query: Vec<_> = url.query_pairs().collect();
        assert_eq!(query.len(), 2);
        assert!(query.iter().any(|(k, v)| k == "timeout" && v == "2000"));
        let expected_url = if index == 4 { STALE_URL } else { PROBE_URL };
        assert!(query.iter().any(|(k, v)| k == "url" && v == expected_url));
    }
    assert!(
        lines.iter().all(|line| !line.starts_with("PUT ")
            && !line.starts_with("PATCH ")
            && !line.starts_with("DELETE ")),
        "{lines:?}"
    );
}

// Executed only as the synthetic managed child, never as part of the normal suite.
#[test]
#[ignore = "test-owned fake Meow subprocess"]
fn fake_controller_child() {
    let Some(config_path) = std::env::var_os("PAW_FAKE_CONFIG") else {
        return;
    };
    let config = fs::read_to_string(config_path).unwrap();
    let config: serde_json::Value = serde_saphyr::from_str(&config).unwrap();
    let dir = PathBuf::from(std::env::var_os("PAW_FAKE_DIR").unwrap());
    if let Ok(delay) = fs::read_to_string(dir.join("delay-before-listen")) {
        thread::sleep(Duration::from_secs(delay.parse().unwrap()));
    }
    let controller = TcpListener::bind(config["external-controller"].as_str().unwrap()).unwrap();
    let mixed = TcpListener::bind((
        Ipv4Addr::LOCALHOST,
        config["mixed-port"].as_u64().unwrap() as u16,
    ))
    .unwrap();
    thread::spawn(move || {
        for connection in mixed.incoming() {
            drop(connection.unwrap());
        }
    });
    let secret = config["secret"].as_str().unwrap().to_owned();
    for connection in controller.incoming() {
        let stream = connection.unwrap();
        let secret = secret.clone();
        let dir = dir.clone();
        thread::spawn(move || serve(stream, &secret, &dir));
    }
}

fn serve(mut stream: TcpStream, secret: &str, dir: &Path) {
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let mut reader = BufReader::new(&mut stream);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let request = line.trim_end().to_owned();
    let mut authorized = false;
    let mut content_length = 0;
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
            break;
        }
        authorized |= line
            .trim()
            .eq_ignore_ascii_case(&format!("authorization: Bearer {secret}"));
        if let Some((field, value)) = line.split_once(':')
            && field.eq_ignore_ascii_case("Content-Length")
        {
            content_length = value.trim().parse().unwrap();
        }
    }
    assert!(authorized, "{request}");
    {
        let _guard = REQUEST_LOG.lock().unwrap();
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("requests"))
            .unwrap()
            .write_all(format!("{request}\n").as_bytes())
            .unwrap();
    }
    let path = request.split_whitespace().nth(1).unwrap();
    let (status, body) = if path == "/" {
        ("200 OK", serde_json::json!({"hello":"meow"}))
    } else if request.starts_with("PUT ")
        && path == "/configs"
        && dir.join("sample-during-reload").exists()
    {
        // Consume the small request body before sending 204 and closing;
        // otherwise packet boundaries can decide whether the client sees a reset.
        assert!((1..=16 * 1024).contains(&content_length));
        reader.read_exact(&mut vec![0; content_length]).unwrap();
        fs::write(dir.join("sample-after-reload"), "reload").unwrap();
        let _ = write!(
            stream,
            "HTTP/1.1 204 No Content\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
        );
        return;
    } else if request.starts_with("PUT ")
        && path == "/configs"
        && dir.join("accept-subscription-reload").exists()
    {
        assert!((1..=16 * 1024).contains(&content_length));
        let mut body = vec![0; content_length];
        reader.read_exact(&mut body).unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let yaml = fs::read_to_string(json["path"].as_str().unwrap()).unwrap();
        let config: serde_json::Value = serde_saphyr::from_str(&yaml).unwrap();
        if dir.join("reject-subscription-reload").exists() {
            assert_eq!(config["mode"], "rule");
            ("400 Bad Request", serde_json::json!({}))
        } else {
            assert_eq!(config["mode"], "global");
            fs::write(dir.join("applied-mode"), "global").unwrap();
            let _ = write!(
                stream,
                "HTTP/1.1 204 No Content\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
            );
            return;
        }
    } else if path == "/configs" {
        let mode = fs::read_to_string(dir.join("applied-mode")).unwrap_or_else(|_| {
            if dir.join("probe-rule-mode").exists() {
                "rule"
            } else {
                "direct"
            }
            .into()
        });
        ("200 OK", serde_json::json!({"mode":mode}))
    } else if path == "/proxies" {
        let mut routes = serde_json::Map::new();
        for name in ["Alpha", "Failure", "Zero", "Ambiguous"] {
            routes.insert(name.into(), serde_json::json!({"type":"Direct"}));
        }
        routes.insert("Root".into(), serde_json::json!({"type":"Selector", "now":"Alpha", "all":["Alpha", "Nested", "Alpha", "Ambiguous", "Collision", "Missing"]}));
        routes.insert("Nested".into(), serde_json::json!({"type":"Selector", "all":["Provider Only", "Failure", "Zero", "Root"]}));
        routes.insert(
            "Collision".into(),
            serde_json::json!({"type":"Selector", "all":["Alpha"]}),
        );
        let names: Vec<_> = (0..=GROUP_PROBE_TARGET_LIMIT)
            .map(|i| format!("Large{i}"))
            .collect();
        for name in &names {
            routes.insert(name.clone(), serde_json::json!({"type":"Direct"}));
        }
        routes.insert(
            "Large".into(),
            serde_json::json!({"type":"Selector", "all":names}),
        );
        ("200 OK", serde_json::json!({"proxies":routes}))
    } else if path == "/providers/proxies" && dir.join("sample-during-reload").exists() {
        let (entered, release, provider) = if dir.join("sample-after-reload").exists() {
            ("new-sample-entered", "release-new-sample", "NewSample")
        } else {
            ("old-sample-entered", "release-old-sample", "OldSample")
        };
        fs::write(dir.join(entered), "held").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !dir.join(release).exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        (
            "200 OK",
            serde_json::json!({"providers":{(provider):{"vehicleType":"File","proxies":[]}}}),
        )
    } else if path == "/providers/proxies" && dir.join("hold-inventory-read").exists() {
        // Keep the socket open beyond the controller client deadline. Only
        // the test-owned child is affected; the owner can still stop it.
        thread::sleep(Duration::from_secs(5));
        return;
    } else if path == "/providers/proxies" && dir.join("provider-batch").exists() {
        (
            "200 OK",
            serde_json::json!({"providers":{
                "A HTTP":{"vehicleType":"HTTP","proxies":[]},
                "B":{"vehicleType":"http","proxies":[]},
                "Local":{"vehicleType":"File","proxies":[]}
            }}),
        )
    } else if request.starts_with("PUT ") && path == "/providers/proxies/A%20HTTP" {
        if dir.join("disconnect-provider").exists() {
            fs::write(dir.join("server-write-still-running"), "held").unwrap();
            stream.shutdown(std::net::Shutdown::Both).unwrap();
            // Simulate the server keeping work alive after the client has lost its reply.
            thread::sleep(Duration::from_secs(8));
            fs::write(dir.join("server-write-finished"), "done").unwrap();
            return;
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while !dir.join("release-helpers").exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let _ = write!(
            stream,
            "HTTP/1.1 204 No Content\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
        );
        return;
    } else if request.starts_with("PUT ") && path == "/providers/proxies/B" {
        ("503 Service Unavailable", serde_json::json!({}))
    } else if path == "/providers/proxies" {
        (
            "200 OK",
            serde_json::json!({"providers":{"Feed":{"proxies":[{"name":"Provider Only","type":"Direct"},{"name":"Ambiguous","type":"Direct"},{"name":"Collision","type":"Direct"}]}}}),
        )
    } else if path == "/connections" {
        ("200 OK", serde_json::json!({"connections":[]}))
    } else if path == "/traffic" {
        ("200 OK", serde_json::json!({"up":0,"down":0}))
    } else if path.starts_with("/logs?") {
        ("404 Not Found", serde_json::json!({}))
    } else if path.starts_with("/proxies/Alpha/delay?") {
        if path.contains("example.invalid%2Fstale") {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !dir.join("release").exists() && Instant::now() < deadline {
                thread::sleep(Duration::from_millis(10));
            }
        }
        ("200 OK", serde_json::json!({"delay":17}))
    } else if path.starts_with("/providers/proxies/Feed/Provider%20Only/healthcheck?") {
        ("200 OK", serde_json::json!({"delay":29}))
    } else if path.starts_with("/proxies/Failure/delay?") {
        ("503 Service Unavailable", serde_json::json!({}))
    } else if path.starts_with("/proxies/Zero/delay?") {
        ("200 OK", serde_json::json!({"delay":0}))
    } else {
        ("404 Not Found", serde_json::json!({}))
    };
    let body = format!("{body}\n");
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
}
