"""Offline stopped-engine Home matrix for prebuilt Paw; never builds Paw."""
import argparse
import hashlib
import json
import os
import shutil
import time
from pathlib import Path
import re
import subprocess as sp
import sys

WIDTHS = [(640, 1050), (760, 1050), (1120, 738)]
LOCALES = ["en", "zh-CN"]

def guarded_hosted_namespace():
    assert os.environ["PAW_HOSTED_ISOLATION_VERIFIED"] == "1"
    assert os.getuid() == int(os.environ["PAW_CALLER_UID"]) != 0
    assert os.getgid() == int(os.environ["PAW_CALLER_GID"])
    assert not os.getgroups()
    for kind in ("net", "mnt", "pid"):
        assert os.readlink(f"/proc/self/ns/{kind}") != os.environ[f"PAW_OUTSIDE_{kind.upper()}"]
    status = dict(line.split(":", 1) for line in Path("/proc/self/status").read_text().splitlines() if ":" in line)
    for field in ("CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb"):
        assert int(status[field].strip(), 16) == 0
    assert status["NoNewPrivs"].strip() == "1"
    interfaces = Path("/proc/net/dev").read_text().splitlines()[2:]
    assert [line.split(":")[0].strip() for line in interfaces] == ["lo"]
    assert not Path("/run/dbus/system_bus_socket").exists()


def rendered_content(rgb):
    # RGB quantization is robust to minor antialiasing / compression. Require
    # both visually distinct colors and enough contrasting ink, not just
    # a non-uniform edge or one bright cursor pixel.
    if not rgb or len(rgb) % 3:
        return False
    colors = {(r // 16, g // 16, b // 16) for r, g, b in zip(rgb[0::3], rgb[1::3], rgb[2::3])}
    ink = sum(1 for r, g, b in zip(rgb[0::3], rgb[1::3], rgb[2::3]) if max(r, g, b) < 190)
    return len(colors) >= 12 and ink >= 300


def parse_geometry(report):
    keys = ("Absolute upper-left X", "Absolute upper-left Y", "Width", "Height")
    values = []
    for key in keys:
        rows = re.findall(rf"^[ \t]*{re.escape(key)}:[ \t]*(-?[0-9]+)[ \t]*$", report, re.M)
        assert len(rows) == 1, f"invalid X11 geometry field: {key}"
        values.append(int(rows[0]))
    return tuple(values)


def geometry(selector, env):
    report = sp.check_output(
        ["/usr/bin/xwininfo", *selector, "-stats"], env={**env, "LC_ALL": "C"},
        stdin=sp.DEVNULL, text=True, timeout=3,
    )
    return parse_geometry(report)


def exact_visible_client(client, root, expected):
    x, y, width, height = client
    left, top, screen_width, screen_height = root
    return (
        (width, height) == expected and width > 0 and height > 0
        and x >= left and y >= top
        and x + width <= left + screen_width
        and y + height <= top + screen_height
    )


def test_geometry_controls():
    screen = (0, 0, 1280, 1200)
    requested = (640, 1050)
    raw = """
  Absolute upper-left X:  80
  Absolute upper-left Y:  231
  Relative upper-left X:  0
  Relative upper-left Y:  0
  Width: 640
  Height: 1050
  Border width: 0
"""
    clipped = parse_geometry(raw)
    assert clipped == (80, 231, *requested) and screen[3] - clipped[1] == 969
    assert not exact_visible_client(clipped, screen, requested)
    assert not exact_visible_client((16, 16, 640, 969), screen, requested)
    assert exact_visible_client((16, 16, *requested), screen, requested)
    assert exact_visible_client((16, 16, 1120, 738), screen, (1120, 738))
    print("Paw Home geometry controls passed: reject clipped or wrong size; accept exact fully visible client")


def capture_stable(win, filename, env, width, height, assert_owner):
    x = 225 if width >= 820 else 82
    y = 75
    w, h = width - x - 20, min(540, height - y - 20)
    expected = 3 * w * h
    assert not rendered_content(bytes([244]) * expected), "blank-image negative control"
    previous = None
    consecutive = 0
    for _ in range(16):
        assert_owner()
        sp.run(["import", "-window", win, filename], env=env, check=True, timeout=3)
        # Read pixel data from the exact X client capture, not the desktop or
        # sidebar/header. No display or HWND other than the owned window.
        rgb = sp.check_output(["convert", filename, "-crop", f"{w}x{h}+{x}+{y}",
                               "+repage", "-depth", "8", "rgb:-"], env=env, timeout=3)
        assert len(rgb) == expected
        if not rendered_content(rgb):
            previous, consecutive = None, 0
        else:
            digest = hashlib.sha256(rgb).hexdigest()
            consecutive = consecutive + 1 if digest == previous else 1
            previous = digest
            if consecutive == 3:
                return digest
        time.sleep(.16)
    raise AssertionError("Home client content never reached three stable nonblank frames")


def session(binary, sha, root, locale, width, height):
    from x11_smoke import child_ids, eventually, one_window, wm_close

    env = {**os.environ, "HOME": str(root), "LANG": "C.UTF-8",
           "DBUS_SESSION_BUS_ADDRESS": "unix:path=/nonexistent/paw-no-session-bus",
           "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=/nonexistent/paw-no-system-bus"}
    env.pop("MEOW_BIN", None)
    env.pop("WAYLAND_DISPLAY", None)
    assert all(shutil.which(engine, path=env["PATH"]) is None for engine in ("meow", "meow-rs")), "engine on hosted PATH"
    for key in ("CONFIG", "CACHE", "RUNTIME", "DATA", "STATE"):
        path = root / key.lower()
        path.mkdir(mode=0o700, exist_ok=True)
        env["XDG_RUNTIME_DIR" if key == "RUNTIME" else f"XDG_{key}_HOME"] = str(path)
    # Existing Paw uses sibling-engine discovery. Copy the verified exact
    # binary into an empty bin dir, no bundled or installed engine here.
    bin_dir = root / "bin"
    bin_dir.mkdir()
    private = bin_dir / "meow-paw"
    # A hardlink saves disk and will never be edited by the harness.
    os.link(binary, private)
    assert (private.stat().st_dev, private.stat().st_ino) == (binary.stat().st_dev, binary.stat().st_ino)
    with (root / "gui.log").open("w") as log:
        proc = sp.Popen(
            [private, "--page", "overview", "--locale", locale, "--no-tray", "--no-preferences"],
            cwd=root, env=env, stdout=log, stderr=sp.STDOUT,
        )
        try:
            win = str(eventually(lambda: one_window(proc), "isolated Home window"))
            assert int(sp.check_output(["xdotool", "getwindowpid", win], env=env, timeout=3)) == proc.pid
            # Paw starts centered at its default height; expanding in place
            # can leave the lower client off the Xvfb screen. Move the owned
            # client first, then require exact dimensions and full containment.
            sp.run(["xdotool", "windowmove", "--sync", win, "16", "16"],
                   env=env, check=True, timeout=5)
            sp.run(["xdotool", "windowsize", "--sync", win, str(width), str(height)],
                   env=env, check=True, timeout=5)
            screen = geometry(["-root"], env)
            expected = (width, height)

            def assert_client_geometry():
                client = geometry(["-id", win], env)
                assert exact_visible_client(client, screen, expected), (
                    f"X11 client not exactly visible: expected={expected} client={client} root={screen}"
                )
                return client

            client = assert_client_geometry()
            print(f"Paw Home exact client: expected={expected} client={client} root={screen}", flush=True)
            filename = root / "home.png"

            def assert_owner():
                assert proc.poll() is None
                assert int(sp.check_output(["xdotool", "getwindowpid", win], env=env, timeout=3)) == proc.pid
                assert not child_ids(proc.pid), "unexpected app child process"

            digest = capture_stable(win, filename, env, width, height, assert_owner)
            client = assert_client_geometry()
            size = sp.check_output(["identify", "-format", "%wx%h", filename], env=env, timeout=5).decode()
            assert size == f"{width}x{height}", (
                f"X11 image geometry mismatch: expected={width}x{height} observed={size} client={client} root={screen}"
            )
            (root / "evidence.json").write_text(json.dumps({
                "binary_sha256": sha, "viewport": size, "locale": locale,
                "x11_client_bounds": client, "x11_screen_bounds": screen,
                "fixture_seed": "empty Home, no preferences, no profile or engine supplied",
                "stable_content_sha256": digest,
                "scope": "client pixels nonblank and stable; not semantic or parity proof",
            }), encoding="utf-8")
            wm_close(int(win))
            assert proc.wait(6) == 0
            assert not any((root / "config").iterdir()), "unexpected private preferences"
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()

def main():
    p = argparse.ArgumentParser()
    for name in ("baseline", "candidate", "out", "candidate-tools"):
        p.add_argument("--" + name, required=True)
    args = p.parse_args()
    guarded_hosted_namespace()
    Path(args.out).mkdir(mode=0o700)
    assert os.environ["DISPLAY"].startswith(":")
    assert Path(os.environ["XAUTHORITY"]).is_file()
    sys.path.insert(0, args.candidate_tools)
    for name in ("baseline", "candidate"):
        binary = Path(getattr(args, name))
        with binary.open("rb") as f:
            sha = hashlib.file_digest(f, "sha256").hexdigest()
        for locale in LOCALES:
            for width, height in WIDTHS:
                case = Path(args.out) / f"{name}-{locale}-{width}"
                case.mkdir(mode=0o700)
                session(binary, sha, case, locale, width, height)

if __name__ == "__main__":
    main()
