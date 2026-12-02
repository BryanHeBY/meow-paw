//! Shared lifecycle for an isolated Meow instance owned by Paw.
use crate::{
    engine::controller::{Controller, ControllerError},
    profile::Profile,
};
use std::{
    ffi::OsStr,
    fmt::Write as _,
    fs,
    io::{self, Error, ErrorKind, Write as _},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream},
    path::Path,
    process::ExitStatus,
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos::OwnedChild;
#[cfg(target_os = "macos")]
pub use macos::{SUPERVISOR_ARG, run_supervisor};
#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
use linux::OwnedChild;
#[cfg(windows)]
use windows::OwnedChild;

pub const DEFAULT_MIXED_PORT: u16 = 7890;

#[derive(Debug)]
pub(crate) struct MixedPortConflict(pub(crate) u16);

impl std::fmt::Display for MixedPortConflict {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "Paw mixed proxy port 127.0.0.1:{} is already in use; choose another port with --mixed-port",
            self.0,
        )
    }
}

impl std::error::Error for MixedPortConflict {}

fn reserve_mixed_port(port: u16) -> io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|error| {
        if error.kind() == ErrorKind::AddrInUse {
            Error::new(ErrorKind::AddrInUse, MixedPortConflict(port))
        } else {
            error
        }
    })
}

fn reserve_listener_ports(mixed_port: u16) -> io::Result<(TcpListener, TcpListener)> {
    let mixed = reserve_mixed_port(mixed_port)?;
    let controller = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    Ok((mixed, controller))
}

pub struct Session {
    pub controller: Controller,
    pub mixed_port: u16,
    process: OwnedChild,
    directory: TempDir,
    controller_addr: SocketAddrV4,
    secret: String,
    https_policy_supported: bool,
}

impl Session {
    pub fn launch(
        binary: &Path,
        profile: &Profile,
        cancelled: impl Fn() -> bool,
    ) -> io::Result<Self> {
        Self::launch_with_mixed_port(binary, profile, DEFAULT_MIXED_PORT, cancelled)
    }

    /// A port of zero requests an ephemeral listener for isolated fixtures.
    pub fn launch_with_mixed_port(
        binary: &Path,
        profile: &Profile,
        requested_port: u16,
        cancelled: impl Fn() -> bool,
    ) -> io::Result<Self> {
        let binary = binary.canonicalize()?;
        let directory = session_directory()?;
        let config = directory.path().join("config.yaml");
        // Reserve the requested port first so the dynamic controller cannot take it.
        let (mixed_slot, control_slot) = reserve_listener_ports(requested_port)?;
        let mixed_port = mixed_slot.local_addr()?.port();
        let controller_addr =
            SocketAddrV4::new(Ipv4Addr::LOCALHOST, control_slot.local_addr()?.port());
        let mut raw_secret = [0_u8; 32];
        getrandom::fill(&mut raw_secret)
            .map_err(|_| Error::other("Could not generate a controller secret"))?;
        let secret = raw_secret
            .iter()
            .fold(String::with_capacity(64), |mut hex, byte| {
                let _ = write!(hex, "{byte:02x}");
                hex
            });
        let https_policy_supported = Self::detect_https_policy(
            &binary,
            directory.path(),
            controller_addr,
            mixed_port,
            &secret,
            &cancelled,
        )?;
        let candidate = profile
            .managed_with_https(controller_addr, mixed_port, &secret, https_policy_supported)
            .map_err(Error::other)?;
        write_config(&config, candidate.as_bytes())?;
        let mut args = vec![
            OsStr::new("--no-external-plugins"),
            OsStr::new("-d"),
            directory.path().as_os_str(),
            OsStr::new("-f"),
            config.as_os_str(),
        ];
        if https_policy_supported {
            args.push(OsStr::new("--providers-require-https"));
        }
        if cancelled() {
            return Err(Error::from(ErrorKind::Interrupted));
        }
        let mut preflight_args = args.to_vec();
        preflight_args.push(OsStr::new("-t"));
        let mut preflight = OwnedChild::spawn(&binary, directory.path(), &preflight_args)?;
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            if cancelled() {
                return Err(Error::from(ErrorKind::Interrupted));
            }
            if let Some(status) = preflight.try_wait()? {
                if !status.success() {
                    return Err(Error::other(format!(
                        "Meow rejected the candidate configuration ({status})"
                    )));
                }
                break;
            }
            if Instant::now() >= deadline {
                return Err(Error::new(
                    ErrorKind::TimedOut,
                    "Configuration preflight timed out",
                ));
            }
            thread::sleep(Duration::from_millis(30));
        }
        drop(preflight);
        let budget = StartupBudget::for_profile(profile, directory.path());
        drop(control_slot);
        drop(mixed_slot);
        let mut process = OwnedChild::spawn(&binary, directory.path(), &args)?;
        let controller =
            Controller::new(controller_addr.into(), secret.clone()).map_err(Error::other)?;
        controller.set_group_declarations(profile);
        let started = Instant::now();
        wait_for_listeners(
            budget,
            || started.elapsed(),
            thread::sleep,
            &cancelled,
            || process.try_wait(),
            || {
                TcpStream::connect_timeout(
                    &(Ipv4Addr::LOCALHOST, mixed_port).into(),
                    MIXED_PROBE_TIMEOUT,
                )
                .is_ok()
            },
            || controller.verify().is_ok(),
        )?;
        Ok(Self {
            controller,
            mixed_port,
            process,
            directory,
            controller_addr,
            secret,
            https_policy_supported,
        })
    }

    fn detect_https_policy(
        binary: &Path,
        directory: &Path,
        controller: SocketAddrV4,
        mixed_port: u16,
        secret: &str,
        cancelled: &impl Fn() -> bool,
    ) -> io::Result<bool> {
        // A network-free known-good probe cannot leak profile contents, and
        // recognizes older Meow builds by their rejecting the new CLI flag.
        let source = "mode: direct\nrules: ['MATCH,DIRECT']\n";
        let probe = Profile::parse(source)
            .map_err(Error::other)?
            .managed(controller, mixed_port, secret)
            .map_err(Error::other)?;
        let mut file = tempfile::Builder::new()
            .prefix("capability-")
            .suffix(".yaml")
            .tempfile_in(directory)?;
        file.write_all(probe.as_bytes())?;
        let args = [
            OsStr::new("--no-external-plugins"),
            OsStr::new("--providers-require-https"),
            OsStr::new("-d"),
            directory.as_os_str(),
            OsStr::new("-f"),
            file.path().as_os_str(),
            OsStr::new("-t"),
        ];
        let mut process = OwnedChild::spawn(binary, directory, &args)?;
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            if cancelled() {
                return Err(Error::from(ErrorKind::Interrupted));
            }
            if let Some(status) = process.try_wait()? {
                return Ok(status.success());
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            thread::sleep(Duration::from_millis(30));
        }
    }

    pub(crate) fn apply_profile(&self, profile: &Profile) -> Result<(), ApplyError> {
        let prepared = profile
            .managed_with_https(
                self.controller_addr,
                self.mixed_port,
                &self.secret,
                self.https_policy_supported,
            )
            .map_err(Error::other)
            .map_err(ApplyError::Prepare)?;
        let mut staging = tempfile::Builder::new()
            .prefix("apply-")
            .suffix(".yaml")
            .tempfile_in(self.directory.path())
            .map_err(ApplyError::Prepare)?;
        staging
            .write_all(prepared.as_bytes())
            .map_err(ApplyError::Prepare)?;
        self.controller
            .reload_config(staging.path())
            .map_err(ApplyError::Reload)?;
        self.controller.set_group_declarations(profile);
        Ok(())
    }

    /// Fail closed before exporting the mixed port to an operating-system proxy.
    /// Ordinary Paw sessions can still run on platforms without socket-owner evidence.
    #[cfg(not(target_os = "macos"))]
    pub fn verified_mixed_listener_addr(&mut self) -> io::Result<SocketAddrV4> {
        if self.process.try_wait()?.is_some() {
            return Err(Error::other("the managed Meow process has exited"));
        }
        self.controller.verify().map_err(Error::other)?;
        let endpoint = SocketAddrV4::new(Ipv4Addr::LOCALHOST, self.mixed_port);
        #[cfg(target_os = "linux")]
        linux::verify_loopback_listener_owner(self.process.id(), endpoint)?;
        #[cfg(windows)]
        windows::verify_loopback_listener_owner(self.process.id()?, endpoint)?;
        if self.process.try_wait()?.is_some() {
            return Err(Error::other("the managed Meow process has exited"));
        }
        Ok(endpoint)
    }

    #[cfg(target_os = "macos")]
    pub fn verified_mixed_listener_addr(&mut self) -> io::Result<SocketAddrV4> {
        Err(Error::new(
            ErrorKind::Unsupported,
            "macOS mixed listener ownership is not verified for system proxy",
        ))
    }

    pub fn status(&mut self) -> io::Result<Option<ExitStatus>> {
        self.process.try_wait()
    }

    pub fn stop(mut self) -> io::Result<()> {
        self.process.stop()
    }
}

const NORMAL_START_BUDGET: Duration = Duration::from_secs(6);
// One short exceptional window for a known cold GeoIP input, not a
// guarantee for the core's complete download or fallback retry budget.
const COLD_GEOIP_START_BUDGET: Duration = Duration::from_secs(15);
const MIXED_PROBE_TIMEOUT: Duration = Duration::from_millis(100);
const READY_POLL: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartupBudget {
    Normal,
    MissingGeoIp,
}

impl StartupBudget {
    fn for_profile(profile: &Profile, directory: &Path) -> Self {
        Self::for_geoip_input(profile.declares_geoip(), || country_mmdb_present(directory))
    }

    fn for_geoip_input(declared: bool, asset_present: impl FnOnce() -> io::Result<bool>) -> Self {
        if declared && matches!(asset_present(), Ok(false)) {
            Self::MissingGeoIp
        } else {
            Self::Normal
        }
    }

    const fn duration(self) -> Duration {
        match self {
            Self::Normal => NORMAL_START_BUDGET,
            Self::MissingGeoIp => COLD_GEOIP_START_BUDGET,
        }
    }
}

fn country_mmdb_present(directory: &Path) -> io::Result<bool> {
    // Bundled core's default_geoip_path accepts exact and case-insensitive
    // Country.mmdb in -d. Paw rejects geodata path overrides before launch.
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_name().eq_ignore_ascii_case("Country.mmdb") {
            // Any matching path is conservative: a present but invalid seed
            // is not evidence of a missing-asset startup.
            return Ok(true);
        }
    }
    Ok(false)
}

fn wait_for_listeners(
    budget: StartupBudget,
    elapsed: impl Fn() -> Duration,
    mut sleep: impl FnMut(Duration),
    cancelled: impl Fn() -> bool,
    mut status: impl FnMut() -> io::Result<Option<ExitStatus>>,
    mut mixed_ready: impl FnMut() -> bool,
    mut controller_ready: impl FnMut() -> bool,
) -> io::Result<()> {
    let deadline = budget.duration();
    let mut observed_mixed_listener = false;
    loop {
        if cancelled() {
            return Err(Error::from(ErrorKind::Interrupted));
        }
        if let Some(status) = status()? {
            return Err(Error::other(format!(
                "Meow exited before its listeners became ready ({status}); configuration preflight does not check network bootstrap"
            )));
        }
        if elapsed() >= deadline {
            let reason = if observed_mixed_listener {
                "Meow mixed listener responded, but controller readiness was not confirmed"
            } else if budget == StartupBudget::MissingGeoIp {
                "Meow did not open its listeners; the profile requires GeoIP and the session had no local Country.mmdb"
            } else {
                "Meow did not open its listeners"
            };
            return Err(Error::new(
                ErrorKind::TimedOut,
                format!("{reason} ({} s startup budget)", deadline.as_secs()),
            ));
        }

        // Do not start the authenticated HTTP check on a merely reserved
        // controller endpoint while the child is still bootstrapping.
        let mixed = mixed_ready();
        observed_mixed_listener |= mixed;
        if cancelled() {
            return Err(Error::from(ErrorKind::Interrupted));
        }
        if mixed && elapsed() < deadline && controller_ready() {
            if cancelled() {
                return Err(Error::from(ErrorKind::Interrupted));
            }
            if elapsed() < deadline && status()?.is_none() {
                return Ok(());
            }
        }
        sleep(READY_POLL.min(deadline.saturating_sub(elapsed())));
    }
}

#[cfg(test)]
mod readiness_tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn seven_second_cold_bootstrap_is_not_a_readiness_timeout() {
        let time = Cell::new(Duration::ZERO);
        wait_for_listeners(
            StartupBudget::MissingGeoIp,
            || time.get(),
            |step| time.set(time.get() + step),
            || false,
            || Ok(None),
            || time.get() >= Duration::from_secs(7),
            || true,
        )
        .unwrap();
        assert_eq!(time.get(), Duration::from_secs(7));
    }

    #[test]
    fn absent_listener_is_bounded_and_does_not_probe_controller() {
        let time = Cell::new(Duration::ZERO);
        let error = wait_for_listeners(
            StartupBudget::Normal,
            || time.get(),
            |step| time.set(time.get() + step),
            || false,
            || Ok(None),
            || false,
            || panic!("controller must not be probed before mixed readiness"),
        )
        .unwrap_err();
        assert_eq!(time.get(), NORMAL_START_BUDGET);
        assert_eq!(error.kind(), ErrorKind::TimedOut);
        assert!(error.to_string().contains("6 s startup budget"));
    }

    #[test]
    fn extra_window_requires_declared_geoip_and_known_absence() {
        use StartupBudget::{MissingGeoIp, Normal};

        assert_eq!(
            StartupBudget::for_geoip_input(false, || panic!("no file check needed")),
            Normal
        );
        assert_eq!(StartupBudget::for_geoip_input(true, || Ok(true)), Normal);
        assert_eq!(
            StartupBudget::for_geoip_input(true, || Err(ErrorKind::PermissionDenied.into())),
            Normal
        );
        assert_eq!(
            StartupBudget::for_geoip_input(true, || Ok(false)),
            MissingGeoIp
        );
    }

    #[test]
    fn exited_child_is_rejected_without_listener_probes() {
        let error = wait_for_listeners(
            StartupBudget::MissingGeoIp,
            || Duration::ZERO,
            |_| panic!("an exited child must not be polled again"),
            || false,
            || Ok(Some(ExitStatus::default())),
            || panic!("mixed probe must not run after exit"),
            || panic!("controller probe must not run after exit"),
        )
        .unwrap_err();
        assert!(error.to_string().contains("Meow exited"));
    }

    #[test]
    fn late_controller_response_cannot_mark_ready() {
        let time = Cell::new(Duration::ZERO);
        let error = wait_for_listeners(
            StartupBudget::MissingGeoIp,
            || time.get(),
            |step| time.set(time.get() + step),
            || false,
            || Ok(None),
            || true,
            || {
                time.set(COLD_GEOIP_START_BUDGET);
                true
            },
        )
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
        assert!(
            error
                .to_string()
                .contains("controller readiness was not confirmed")
        );
    }

    #[test]
    fn cancellation_during_controller_probe_wins_over_success() {
        let cancelled = Cell::new(false);
        let error = wait_for_listeners(
            StartupBudget::MissingGeoIp,
            || Duration::ZERO,
            |_| panic!("the cancelled operation must not poll again"),
            || cancelled.get(),
            || Ok(None),
            || true,
            || {
                cancelled.set(true);
                true
            },
        )
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Interrupted);
    }
}

fn session_directory() -> io::Result<TempDir> {
    let mut builder = tempfile::Builder::new();
    builder.prefix("meow-paw-");
    // Set the mode on mkdir itself, before any credentials enter the directory.
    #[cfg(unix)]
    builder.permissions(fs::Permissions::from_mode(0o700));
    builder.tempdir()
}

fn write_config(path: &Path, contents: &[u8]) -> io::Result<()> {
    #[cfg(unix)]
    {
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?
            .write_all(contents)
    }
    #[cfg(not(unix))]
    {
        fs::write(path, contents)
    }
}

pub(crate) enum ApplyError {
    Prepare(io::Error),
    Reload(ControllerError),
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::{session_directory, write_config};
    use std::{fs, os::unix::fs::PermissionsExt, process::Command};

    #[test]
    fn managed_config_permissions_with_permissive_umask() {
        const CHILD: &str = "MEOW_PAW_PERMISSION_TEST_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let output = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "engine::session::tests::managed_config_permissions_with_permissive_umask",
                    "--nocapture",
                ])
                .env(CHILD, "1")
                .output()
                .unwrap();
            assert!(
                output.status.success()
                    && String::from_utf8_lossy(&output.stdout).contains("permissions verified"),
                "isolated permission test failed: {}\n{}\n{}",
                output.status,
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr),
            );
            return;
        }

        // This test runs alone in a child process, so it cannot change the
        // umask of other concurrently running tests.
        unsafe { libc::umask(0) };
        let directory = session_directory().unwrap();
        assert_eq!(
            directory.path().metadata().unwrap().permissions().mode() & 0o777,
            0o700
        );

        let config = directory.path().join("config.yaml");
        write_config(&config, b"synthetic config").unwrap();
        assert_eq!(
            config.metadata().unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            write_config(&config, b"replacement").unwrap_err().kind(),
            std::io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read(config).unwrap(), b"synthetic config");
        println!("permissions verified");
    }
}

impl ApplyError {
    pub(crate) fn rejected(&self) -> bool {
        matches!(
            self,
            Self::Prepare(_) | Self::Reload(ControllerError::Status(400..=499))
        )
    }

    pub(crate) fn message(&self) -> String {
        match self {
            Self::Prepare(error) => error.to_string(),
            Self::Reload(error) if self.rejected() => format!("Meow rejected the profile: {error}"),
            Self::Reload(_) => "Meow did not confirm the change. Apply a profile again to confirm which configuration is running.".into(),
        }
    }
}

#[cfg(test)]
mod mixed_port_tests {
    use super::*;

    #[test]
    fn ephemeral_fixture_reserves_distinct_loopback_proxy_and_controller() -> io::Result<()> {
        let (mixed, controller) = reserve_listener_ports(0)?;
        let (mixed, controller) = (mixed.local_addr()?, controller.local_addr()?);
        assert!(mixed.ip().is_loopback() && controller.ip().is_loopback());
        assert_ne!(mixed.port(), 0);
        assert_ne!(controller.port(), 0);
        assert_ne!(mixed.port(), controller.port());
        Ok(())
    }

    #[test]
    fn occupied_mixed_port_is_not_stolen_or_replaced() -> io::Result<()> {
        assert_eq!(DEFAULT_MIXED_PORT, 7890);
        let existing = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = existing.local_addr()?.port();
        let binary = std::env::current_exe()?;
        let profile = Profile::parse(
            "mode: direct
rules: ['MATCH,DIRECT']
",
        )
        .map_err(Error::other)?;
        let error = match Session::launch_with_mixed_port(&binary, &profile, port, || false) {
            Ok(_) => return Err(Error::other("occupied port was accepted")),
            Err(error) => error,
        };
        assert_eq!(error.kind(), ErrorKind::AddrInUse);
        assert_eq!(
            error
                .get_ref()
                .and_then(|e| e.downcast_ref::<MixedPortConflict>())
                .map(|e| e.0),
            Some(port),
        );
        assert!(
            error
                .to_string()
                .contains(&format!("127.0.0.1:{port} is already in use"))
        );
        assert_eq!(existing.local_addr()?.port(), port);
        Ok(())
    }
}
