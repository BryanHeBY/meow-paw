//! macOS lacks a parent-death signal. Paw owns the supervisor's lease pipe;
//! the supervisor is the sole owner of the core child and never gives it the pipe.
use std::{
    ffi::{OsStr, OsString},
    io::{self, Error, ErrorKind, Read},
    path::Path,
    process::{Child, ChildStdin, Command, ExitStatus, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

pub const SUPERVISOR_ARG: &str = "--paw-owned-core-supervisor";
const POLL: Duration = Duration::from_millis(25);
const STOP_TIMEOUT: Duration = Duration::from_secs(3);

pub(super) struct OwnedChild {
    supervisor: Child,
    lease: Option<ChildStdin>,
}

impl OwnedChild {
    pub(super) fn spawn(binary: &Path, directory: &Path, args: &[&OsStr]) -> io::Result<Self> {
        let mut supervisor = Command::new(std::env::current_exe()?)
            .arg(SUPERVISOR_ARG)
            .arg(binary)
            .args(args)
            .current_dir(directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let lease = supervisor.stdin.take();
        Ok(Self { supervisor, lease })
    }

    pub(super) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.supervisor.try_wait()
    }

    pub(super) fn stop(&mut self) -> io::Result<()> {
        drop(self.lease.take());
        let deadline = Instant::now() + STOP_TIMEOUT;
        loop {
            if self.supervisor.try_wait()?.is_some() {
                return Ok(());
            }
            if Instant::now() >= deadline {
                // Killing the supervisor here could orphan the child it is reaping.
                return Err(Error::new(
                    ErrorKind::TimedOut,
                    "Meow's owner has not exited",
                ));
            }
            thread::sleep(POLL);
        }
    }
}

impl Drop for OwnedChild {
    fn drop(&mut self) {
        if self.lease.is_some() {
            let _ = self.stop();
        }
    }
}

pub fn run_supervisor(mut args: impl Iterator<Item = OsString>) -> io::Result<i32> {
    let binary = args.next().ok_or(ErrorKind::InvalidInput)?;
    if !Path::new(&binary).is_absolute() {
        return Err(ErrorKind::InvalidInput.into());
    }
    let (closed, lease) = mpsc::channel();
    thread::Builder::new()
        .name("paw-meow-lease".into())
        .spawn(move || {
            // One read is sufficient: this is a liveness pipe, not a command channel.
            let _ = io::stdin().lock().read(&mut [0; 1]);
            let _ = closed.send(());
        })?;
    let mut core = Command::new(binary)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    loop {
        match core.try_wait() {
            Ok(Some(status)) => return Ok(status.code().unwrap_or(1)),
            Ok(None) => {}
            Err(error) => {
                let _ = core.kill();
                let _ = core.wait();
                return Err(error);
            }
        }
        if !matches!(
            lease.recv_timeout(POLL),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            // This Child has not been reaped; only its exact PID is signalled.
            match core.kill() {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::InvalidInput => {}
                Err(error) => return Err(error),
            }
            core.wait()?;
            return Ok(0);
        }
    }
}
