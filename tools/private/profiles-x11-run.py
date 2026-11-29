"""Bounded native X11 for the already deprivileged, isolated CI process."""
import os
from pathlib import Path
import secrets
import signal
import stat
import subprocess as sp
import sys
import tempfile
import time

DISPLAY = ":99"
SOCKET = Path("/tmp/.X11-unix/X99")
PHASES = {"display-preflight": 5, "click-tests": 90, "native-capture": 160}


def stage(label):
    print(f"Paw Profiles X11 phase: {label}", flush=True)


def stop_owned(proc):
    if proc.poll() is not None:
        return
    try:
        os.killpg(proc.pid, signal.SIGTERM)
    except ProcessLookupError:
        pass
    try:
        proc.wait(timeout=3)
    except sp.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        proc.wait(timeout=3)


def run_owned(argv, env, seconds):
    with sp.Popen(argv, env=env, stdin=sp.DEVNULL, start_new_session=True) as child:
        try:
            return child.wait(timeout=seconds)
        finally:
            stop_owned(child)


def ready(server, env):
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        if server.poll() is not None:
            raise RuntimeError(f"server-exited-before-ready ({server.returncode})")
        if SOCKET.is_socket():
            try:
                check = sp.run(
                    ["/usr/bin/xdpyinfo", "-display", DISPLAY],
                    env=env, stdin=sp.DEVNULL, stdout=sp.DEVNULL,
                    stderr=sp.DEVNULL, timeout=1,
                )
            except sp.TimeoutExpired:
                pass
            else:
                if check.returncode == 0:
                    return
        time.sleep(.1)
    raise RuntimeError("authenticated-local-display-timeout")


def software_vulkan(env):
    stage("resolve-packaged-lavapipe")
    allowed = {
        "/usr/share/vulkan/icd.d/lvp_icd.x86_64.json",  # Noble base
        "/usr/share/vulkan/icd.d/lvp_icd.json",        # Noble updates
    }
    try:
        package = sp.run(
            ["/usr/bin/dpkg-query", "-L", "mesa-vulkan-drivers:amd64"],
            env=env, stdin=sp.DEVNULL, text=True, capture_output=True,
            timeout=5,
        )
    except sp.TimeoutExpired:
        raise RuntimeError("lavapipe-package-query-timeout") from None
    names = allowed.intersection(package.stdout.splitlines())
    if package.returncode != 0 or len(names) != 1:
        raise RuntimeError("expected-one-packaged-amd64-lavapipe-manifest")
    manifest = Path(names.pop())
    try:
        info = manifest.lstat()
    except OSError:
        raise RuntimeError("lavapipe-manifest-unavailable") from None
    if (not stat.S_ISREG(info.st_mode) or info.st_uid != 0
            or info.st_mode & 0o022 or not os.access(manifest, os.R_OK)):
        raise RuntimeError("lavapipe-manifest-not-trusted-readable-file")
    # These overrides belong only to the hosted visual child and its probe,
    # never to Cargo, the runner, the click test, or a user machine.
    visual_env = {**env, "VK_DRIVER_FILES": str(manifest), "LIBGL_ALWAYS_SOFTWARE": "1"}
    try:
        probe = sp.run(
            ["/usr/bin/vulkaninfo", "--summary"],
            env=visual_env, stdin=sp.DEVNULL, text=True, capture_output=True,
            timeout=12,
        )
    except sp.TimeoutExpired:
        raise RuntimeError("lavapipe-cpu-vulkan-probe-timeout") from None
    if (probe.returncode != 0 or "PHYSICAL_DEVICE_TYPE_CPU" not in probe.stdout
            or "llvmpipe" not in probe.stdout.lower()):
        raise RuntimeError("lavapipe-cpu-vulkan-unavailable")
    stage("packaged-lavapipe-cpu-vulkan-verified")
    return visual_env


def main(argv):
    stage("input-check")
    assert len(argv) >= 2 and argv[0] in PHASES
    label, command = argv[0], argv[1:]
    assert Path(command[0]).is_absolute()
    assert os.environ.get("PAW_HOSTED_ISOLATION_VERIFIED") == "1"
    assert os.getuid() == os.geteuid() == int(os.environ["PAW_CALLER_UID"]) != 0
    assert os.getgid() == os.getegid() == int(os.environ["PAW_CALLER_GID"])
    assert not os.getgroups()
    assert "DISPLAY" not in os.environ and "XAUTHORITY" not in os.environ
    assert not SOCKET.exists()

    with tempfile.TemporaryDirectory(prefix="paw-x11-", dir="/tmp") as scratch:
        auth = Path(scratch) / "authorization"
        auth.touch(mode=0o600, exist_ok=False)
        env = {**os.environ, "DISPLAY": DISPLAY, "XAUTHORITY": str(auth)}
        stage("write-private-authorization")
        # Keep the synthetic MIT-MAGIC-COOKIE-1 out of argv and logs.
        material = f"add {DISPLAY} MIT-MAGIC-COOKIE-1 {secrets.token_hex(16)}\n"
        try:
            result = sp.run(
                ["/usr/bin/xauth", "-q", "-f", str(auth), "source", "-"],
                env=env, input=material, text=True, capture_output=True, timeout=5,
            )
        except sp.TimeoutExpired:
            raise RuntimeError("authorization-timeout") from None
        if result.returncode != 0 or not auth.stat().st_size:
            raise RuntimeError("authorization-failed")

        stage("start-private-server")
        # No xvfb-run/SIGUSR1 handshake. Directly own the server and only admit
        # clients after an authenticated X request on the exact local display.
        with sp.Popen(
            ["/usr/bin/Xvfb", DISPLAY, "-screen", "0", "1280x1200x24",
             "-nolisten", "tcp", "-auth", str(auth)],
            env=env, stdin=sp.DEVNULL, stdout=sp.DEVNULL, stderr=sp.DEVNULL,
            start_new_session=True,
        ) as server:
            try:
                ready(server, env)
                stage("authenticated-display-ready")
                if label in ("display-preflight", "native-capture"):
                    env = software_vulkan(env)
                stage(f"{label}-begin")
                try:
                    status = run_owned(command, env, PHASES[label])
                except sp.TimeoutExpired:
                    raise RuntimeError(f"{label}-timeout") from None
                if status:
                    raise RuntimeError(f"{label}-failed ({status})")
                stage(f"{label}-passed")
            finally:
                stop_owned(server)
                stage("private-server-reaped")


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except RuntimeError as error:
        stage(str(error))
        sys.exit(1)
