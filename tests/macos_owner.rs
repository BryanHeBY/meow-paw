#![cfg(all(target_os = "macos", feature = "desktop"))]

use meow_paw::engine::session::SUPERVISOR_ARG;
use std::{
    fs, io,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[test]
fn macos_owner_reaps_its_child_when_paw_closes_the_lease() -> io::Result<()> {
    let scratch = tempfile::tempdir()?;
    let receipt = scratch.path().join("child.pid");
    let mut supervisor = Command::new(env!("CARGO_BIN_EXE_meow-paw"))
        .args([SUPERVISOR_ARG, "/bin/sh", "-c"])
        .arg(r#"printf '%s\n' "$$" >"$1"; exec /bin/sleep 20"#)
        .arg("fixture")
        .arg(&receipt)
        .stdin(Stdio::piped())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(4);
    let pid = loop {
        if let Ok(raw) = fs::read_to_string(&receipt)
            && let Ok(pid) = raw.trim().parse::<u32>()
        {
            break pid;
        }
        assert!(supervisor.try_wait()?.is_none(), "supervisor exited early");
        assert!(Instant::now() < deadline, "fixture did not spawn");
        thread::sleep(Duration::from_millis(20));
    };
    let alive = || {
        Command::new("/bin/kill")
            .args(["-0", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
    };
    assert!(alive()?);
    drop(supervisor.stdin.take());
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        if let Some(status) = supervisor.try_wait()? {
            assert!(status.success(), "{status}");
            break;
        }
        assert!(Instant::now() < deadline, "supervisor did not confirm stop");
        thread::sleep(Duration::from_millis(20));
    }
    assert!(!alive()?, "supervised child still exists");
    Ok(())
}

#[test]
fn macos_owner_propagates_a_failed_preflight() -> io::Result<()> {
    let mut supervisor = Command::new(env!("CARGO_BIN_EXE_meow-paw"))
        .args([SUPERVISOR_ARG, "/bin/sh", "-c", "exit 17"])
        .stdin(Stdio::piped())
        .spawn()?;
    let _keep_lease_open = supervisor.stdin.take();
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        if let Some(status) = supervisor.try_wait()? {
            assert_eq!(status.code(), Some(17));
            return Ok(());
        }
        assert!(
            Instant::now() < deadline,
            "supervisor did not propagate status"
        );
        thread::sleep(Duration::from_millis(20));
    }
}
