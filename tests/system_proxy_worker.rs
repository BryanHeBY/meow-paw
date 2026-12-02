#![cfg(target_os = "linux")]

use meow_paw::{
    app::{Desktop, EngineStatus, ProxyState, Snapshot},
    system_proxy::Consent,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires a local Meow binary and /usr/bin/python3; uses an isolated fake desktop"]
fn managed_proxy_worker_uses_only_fixture_desktop() {
    if let Some(path) = std::env::var_os("PAW_TEST_PROXY_FIXTURE") {
        fixture_child(&PathBuf::from(path));
        return;
    }
    let meow = fs::canonicalize(std::env::var_os("MEOW_BIN").expect("set MEOW_BIN")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path().join("bin");
    fs::create_dir(&bin).unwrap();
    for name in ["gsettings", "dconf"] {
        use std::os::unix::fs::PermissionsExt;
        let executable = bin.join(name);
        fs::write(&executable, include_str!("fixtures/fake_gsettings.py")).unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let fake_state = dir.path().join("gsettings.json");
    fs::write(&fake_state, "{}").unwrap();
    // Only the two mock binaries are on PATH. The child cannot accidentally
    // touch the host desktop even when running under a real GNOME session.
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "managed_proxy_worker_uses_only_fixture_desktop",
            "--nocapture",
        ])
        .env("PATH", &bin)
        .env("MEOW_BIN", meow)
        .env("PAW_TEST_PROXY_FIXTURE", dir.path())
        .env("PAW_TEST_GSETTINGS_STATE", fake_state)
        .env("PAW_TEST_FOREIGN_MARKER", dir.path().join("foreign-port"))
        .env("XDG_CURRENT_DESKTOP", "GNOME")
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/not-a-real-desktop-bus",
        )
        .env_remove("DCONF_PROFILE")
        .env_remove("GSETTINGS_BACKEND")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn fixture_child(dir: &Path) {
    assert!(dir.join("bin/gsettings").is_file() && dir.join("bin/dconf").is_file());
    assert_eq!(std::env::var_os("PATH").unwrap(), dir.join("bin"));
    let worker = Desktop::with_desktop_proxy(
        std::env::var_os("MEOW_BIN").map(PathBuf::from),
        0,
        Some(dir.to_owned()),
    )
    .unwrap();
    let state = || fs::read_to_string(dir.join("gsettings.json")).unwrap();
    wait(&worker, |s| s.system_proxy == ProxyState::Off);
    assert_eq!(state(), "{}");
    assert!(!dir.join("system-proxy").exists());
    worker.enable_system_proxy(Consent::GrantedByUser).unwrap();
    wait(&worker, |s| s.system_proxy_error.is_some());
    assert_eq!(state(), "{}");

    let profile = dir.join("profile.yaml");
    fs::write(&profile, "mode: rule\nrules: ['MATCH,DIRECT']\n").unwrap();
    worker.start(profile.clone()).unwrap();
    let EngineStatus::Running { mixed_port } = wait(&worker, |s| {
        matches!(s.engine, EngineStatus::Running { .. })
    })
    .engine
    else {
        unreachable!();
    };
    worker.enable_system_proxy(Consent::GrantedByUser).unwrap();
    wait(
        &worker,
        |s| matches!(s.system_proxy, ProxyState::On(port) if port.get() == mixed_port),
    );
    let expected = state();
    let values: serde_json::Value = serde_json::from_str(&expected).unwrap();
    assert_eq!(values["https/host"], "'127.0.0.1'");
    assert_eq!(values["http/port"], mixed_port.to_string());

    let epoch = worker.snapshot().probe_epoch;
    worker.restart_profile(dir.join("missing.yaml")).unwrap();
    let rejected = wait(&worker, |s| s.action_error.is_some());
    assert_eq!(rejected.probe_epoch, epoch);
    assert!(
        matches!(rejected.engine, EngineStatus::Running { mixed_port: port } if port == mixed_port)
    );
    assert_eq!(state(), expected);

    // A foreign operator changes the desktop. A normal Stop must not
    // clobber that change and must keep the owned listener alive.
    let mut changed = values;
    changed["http/port"] = serde_json::Value::String("3128".into());
    fs::write(dir.join("gsettings.json"), changed.to_string()).unwrap();
    worker.restart_profile(profile.clone()).unwrap();
    let refused = wait(&worker, |s| s.system_proxy == ProxyState::Recovery);
    assert_eq!(refused.probe_epoch, epoch);
    assert!(
        matches!(refused.engine, EngineStatus::Running { mixed_port: port } if port == mixed_port)
    );
    worker.stop();
    let blocked = wait(&worker, |s| s.stop_result == Some(false));
    assert!(matches!(blocked.engine, EngineStatus::Running { .. }));
    assert_eq!(blocked.system_proxy, ProxyState::Recovery);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&state()).unwrap()["http/port"],
        "3128"
    );
    assert!(dir.join("system-proxy/recovery.json").is_file());

    // Simulate the operator returning the settings to the journal's exact
    // match. Clean Stop can now restore the original state and stop Meow.
    fs::write(dir.join("gsettings.json"), expected).unwrap();
    worker.stop();
    let stopped = wait(&worker, |s| s.stop_result == Some(true));
    assert!(matches!(stopped.engine, EngineStatus::Stopped));
    assert_eq!(stopped.system_proxy, ProxyState::Off);
    assert_eq!(state(), "{}");
    assert!(!dir.join("system-proxy/recovery.json").exists());
    // A successful restart may move the listener. The desktop is restored
    // before the old port is closed and the new port requires fresh consent.
    worker.start(profile.clone()).unwrap();
    let before_restart = wait(&worker, |s| {
        matches!(s.engine, EngineStatus::Running { .. })
    });
    worker.enable_system_proxy(Consent::GrantedByUser).unwrap();
    wait(&worker, |s| matches!(s.system_proxy, ProxyState::On(_)));
    let reserve = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let new_port = reserve.local_addr().unwrap().port();
    drop(reserve);
    worker.set_next_mixed_port(std::num::NonZeroU16::new(new_port).unwrap());
    worker.restart_profile(profile).unwrap();
    let restarted = wait(&worker, |s| {
        s.probe_epoch != before_restart.probe_epoch
            && matches!(s.engine, EngineStatus::Running { mixed_port } if mixed_port == new_port)
    });
    assert_eq!(restarted.system_proxy, ProxyState::Off);
    assert_eq!(state(), "{}");
    assert!(!dir.join("system-proxy/recovery.json").exists());
    drop(worker);
    reject_foreign_listener(dir);
}

fn reject_foreign_listener(dir: &Path) {
    use std::{
        net::{Ipv4Addr, TcpListener},
        os::unix::fs::PermissionsExt,
    };

    let executable = dir.join("fake-meow");
    fs::write(&executable, include_str!("fixtures/fake_meow_foreign.py")).unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
    let worker = Desktop::with_desktop_proxy(Some(executable), 0, Some(dir.to_owned())).unwrap();
    wait(&worker, |s| s.system_proxy == ProxyState::Off);
    worker.start(dir.join("profile.yaml")).unwrap();

    // The fake engine publishes the requested port only after Paw released
    // its reservation. Hold it in this test process, not the owned child.
    let deadline = Instant::now() + Duration::from_secs(5);
    let port = loop {
        if let Some(port) = fs::read_to_string(dir.join("foreign-port"))
            .ok()
            .and_then(|raw| raw.parse::<u16>().ok())
        {
            break port;
        }
        assert!(
            Instant::now() < deadline,
            "Fake engine never reached its run path: {:?}",
            worker.snapshot()
        );
        thread::sleep(Duration::from_millis(10));
    };
    let foreign = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
    // Legacy TCP connect readiness passes with the unrelated listener plus
    // the launched child's authenticated controller. Proxy export must not.
    wait(
        &worker,
        |s| matches!(s.engine, EngineStatus::Running { mixed_port } if mixed_port == port),
    );
    worker.enable_system_proxy(Consent::GrantedByUser).unwrap();
    let rejected = wait(&worker, |s| s.system_proxy_error.is_some());
    assert!(
        rejected
            .system_proxy_error
            .unwrap()
            .contains("mixed listener ownership")
    );
    assert_eq!(rejected.system_proxy, ProxyState::Off);
    assert_eq!(
        fs::read_to_string(dir.join("gsettings.json")).unwrap(),
        "{}"
    );
    assert!(!dir.join("system-proxy/recovery.json").exists());
    assert_eq!(foreign.local_addr().unwrap().port(), port);
    worker.stop();
    wait(&worker, |s| s.stop_result == Some(true));
}

fn wait(worker: &Desktop, pred: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        let snap = worker.snapshot();
        if pred(&snap) {
            return snap;
        }
        assert!(!matches!(snap.engine, EngineStatus::Error(_)), "{snap:?}");
        assert!(Instant::now() < deadline, "{snap:?}");
        thread::sleep(Duration::from_millis(30));
    }
}
