"""Exercise the real installed Paw launcher with a private software-only X11 server."""
from collections import Counter
import ctypes as c
import errno
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import socket
import subprocess as sp
import tempfile
from threading import Event, Thread
import time

from x11_smoke import child_ids, eventually, one_window, output, stop, wm_close

class WindowPixels:
    """Read the client drawable itself, never its decorations or the root screen."""

    def __init__(self):
        x = self.x = c.CDLL("libX11.so.6")
        ptr, uid, i, u = c.c_void_p, c.c_ulong, c.c_int, c.c_uint
        for name, ret, args in (
            ("XOpenDisplay", ptr, (c.c_char_p,)),
            ("XCloseDisplay", i, (ptr,)),
            ("XDefaultRootWindow", uid, (ptr,)),
            ("XCreateSimpleWindow", uid, (ptr, uid, i, i, u, u, u, uid, uid)),
            ("XMapWindow", i, (ptr, uid)),
            ("XDestroyWindow", i, (ptr, uid)),
            ("XSync", i, (ptr, i)),
            ("XGetImage", ptr, (ptr, uid, i, i, u, u, uid, i)),
            ("XGetPixel", uid, (ptr, i, i)),
            ("XDestroyImage", i, (ptr,)),
        ):
            fn = getattr(x, name)
            fn.restype, fn.argtypes = ret, args

    def __enter__(self):
        self.display = self.x.XOpenDisplay(None)
        assert self.display, "cannot read the private Xvfb display"
        return self

    def __exit__(self, *_exc):
        self.x.XCloseDisplay(self.display)

    def regions(self, window, width, height):
        # A single flat color or an isolated pixel is not rendered content.
        # Inspect 12 interior tiles and count those with secondary ink on at
        # least 2% of the samples. No exact colors or text positions required.
        margin, step = 16, 6
        w, h = width - 2 * margin, height - 2 * margin
        assert w >= 96 and h >= 96
        image = self.x.XGetImage(self.display, window, margin, margin, w, h, -1, 2)
        assert image, "cannot sample the mapped client drawable"
        bins = [Counter() for _ in range(12)]
        try:
            for y in range(0, h, step):
                for x in range(0, w, step):
                    # Xvfb is explicitly a 24-bit screen; ignore unused bits.
                    bins[(y * 3 // h) * 4 + x * 4 // w][
                        self.x.XGetPixel(image, x, y) & 0xFFFFFF
                    ] += 1
        finally:
            self.x.XDestroyImage(image)
        return sum(
            total - max(tile.values()) >= max(8, (total + 49) // 50)
            for tile in bins if (total := tile.total())
        )

    def unique_action_center(self, window, left, top, right, bottom):
        # Only the strong-blue primary Apply is actionable here. Muted blue
        # badges and secondary buttons deliberately do not count as a hit.
        width, height = right - left, bottom - top
        image = self.x.XGetImage(self.display, window, left, top, width, height, -1, 2)
        assert image, "cannot sample the rendered profile action"
        try:
            rows = [
                [x for x in range(width)
                 if self.x.XGetPixel(image, x, y) & 0xFFFFFF in (0x155CD7, 0x124DB5)]
                for y in range(height)
            ]
        finally:
            self.x.XDestroyImage(image)

        # Ignore isolated colored icons or text. Require a single compact,
        # button-shaped fill with several contiguous rows and columns.
        filled = [y for y, row in enumerate(rows) if len(row) >= 38]
        if not filled or len(filled) != filled[-1] - filled[0] + 1:
            return None
        if not 18 <= len(filled) <= 40:
            return None
        x_counts = Counter(x for y in filled for x in rows[y])
        columns = [x for x in range(width) if x_counts[x] >= 13]
        if not columns or len(columns) != columns[-1] - columns[0] + 1:
            return None
        if not 210 <= len(columns) <= 275 or columns[0] < 4 or columns[-1] >= width - 4:
            return None
        return left + (columns[0] + columns[-1]) // 2, top + (filled[0] + filled[-1]) // 2

    def verify_blank_control(self, width, height):
        root = self.x.XDefaultRootWindow(self.display)
        blank = self.x.XCreateSimpleWindow(
            self.display, root, 0, 0, width, height, 0, 0, 0x609060
        )
        assert blank
        try:
            self.x.XMapWindow(self.display, blank)
            self.x.XSync(self.display, 0)
            regions = self.regions(blank, width, height)
            assert regions == 0, f"mapped uniform control had {regions} nonuniform tiles"
            print("Negative control: mapped uniform client rejected (0/12 tiles).", flush=True)
        finally:
            self.x.XDestroyWindow(self.display, blank)
            self.x.XSync(self.display, 0)


def verified_window(app, width, height):
    win = str(eventually(lambda: one_window(app), "mapped installed Paw window", 18))
    assert int(output("xdotool", "getwindowpid", win)) == app.pid
    assert output("xdotool", "getwindowname", win) == "Meow Paw"
    assert Path(f"/proc/{app.pid}/exe").samefile("/usr/lib/meow-paw/meow-paw")
    sp.run(["xdotool", "windowsize", "--sync", win, str(width), str(height)], check=True, timeout=5)
    geometry = dict(line.split("=", 1) for line in output(
        "xdotool", "getwindowgeometry", "--shell", win
    ).splitlines())
    assert (geometry["WIDTH"], geometry["HEIGHT"]) == (str(width), str(height)), geometry
    with WindowPixels() as pixels:
        def rendered():
            count = pixels.regions(int(win), width, height)
            return count if count >= 2 else None

        ink = eventually(rendered, "Paw client stayed blank after mapping", 12)
        print(f"Owned Paw client content: {ink}/12 nonuniform interior tiles.", flush=True)
    return win


def owns_listener(pid, port):
    process = Path(f"/proc/{pid}")
    expected = f"0100007F:{port:04X}"  # /proc TCP representation of 127.0.0.1.
    try:
        inodes = {
            row[9] for line in (process / "net/tcp").read_text().splitlines()[1:]
            if (row := line.split())[1] == expected and row[3] == "0A"
        }
        sockets = {f"socket:[{inode}]" for inode in inodes}
        if not sockets:
            return False
        for fd in (process / "fd").iterdir():
            try:
                if os.readlink(fd) in sockets:
                    return True
            except FileNotFoundError:
                continue  # An unrelated socket may close during enumeration.
        return False
    except FileNotFoundError:
        return False


def bundled_child(app):
    expected = Path("/usr/lib/meow-paw/meow")
    matches = []
    for pid in child_ids(app.pid):
        try:
            if Path(f"/proc/{pid}/exe").samefile(expected):
                matches.append(pid)
        except FileNotFoundError:
            continue
    assert len(matches) <= 1, "more than one bundled Meow child"
    return matches[0] if matches else None


def click_profile_apply(win):
    # The installed synthetic Profiles capture has a full-width Apply
    # button in the first card (fill x=240..491, y=238..267). Scan the
    # whole action area and reject clipped, missing, or ambiguous hits.
    crop = (224, 218, 505, 295)
    sp.run(["xdotool", "windowfocus", "--sync", win], check=True, timeout=4)
    with WindowPixels() as pixels:
        x, y = eventually(lambda: pixels.unique_action_center(int(win), *crop),
                          "rendered first profile Apply button", 8)
    print(f"Clicking rendered Profiles Apply at ({x}, {y}).", flush=True)
    sp.run(["xdotool", "mousemove", "--window", win, str(x), str(y), "click", "1"],
           check=True, timeout=4)


def port_refused(port):
    with socket.socket() as probe:
        probe.settimeout(.5)
        return probe.connect_ex(("127.0.0.1", port)) == errno.ECONNREFUSED


def bundled_loopback(home, width, height):
    assert {name for _, name in socket.if_nameindex()} == {"lo"}
    mark = "/paw-bundled-loopback"
    body = b"paw-installed-bundled-meow"
    seen = Event()

    class Origin(BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path != mark:
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            seen.set()

        def log_message(self, *_args):
            pass

    with tempfile.TemporaryDirectory(prefix="bundled-", dir=home) as tmp, \
            ThreadingHTTPServer(("127.0.0.1", 0), Origin) as origin:
        fresh = Path(tmp)
        profile = fresh / "packaged-loopback.yaml"
        payload = (
            "mode: rule\nallow-lan: false\nbind-address: '127.0.0.1'\n"
            "dns: {enable: false}\ntun: {enable: false}\n"
            "rules: ['IP-CIDR,127.0.0.0/8,DIRECT,no-resolve', 'MATCH,REJECT']\n"
        ).encode()
        profile.write_bytes(payload)
        env = {**os.environ, "HOME": str(fresh)}
        for key, leaf in (("CONFIG", "config"), ("CACHE", "cache"), ("DATA", "data"),
                          ("STATE", "state"), ("RUNTIME", "run")):
            path = fresh / leaf
            path.mkdir(mode=0o700)
            env[f"XDG_{key}_DIR" if key == "RUNTIME" else f"XDG_{key}_HOME"] = str(path)
        with socket.socket() as reserve:
            reserve.bind(("127.0.0.1", 0))
            port = reserve.getsockname()[1]
        assert port_refused(port)
        thread = Thread(target=origin.serve_forever, daemon=True)
        thread.start()
        app = sp.Popen(["/usr/bin/meow-paw", "--page", "profiles", "--locale", "en",
                        "--no-preferences", "--no-tray", "--profile", str(profile),
                        "--mixed-port", str(port)], cwd=fresh, env=env)
        win = None
        try:
            win = verified_window(app, width, height)
            assert not child_ids(app.pid) and port_refused(port) and not seen.is_set()
            click_profile_apply(win)

            def ready():
                pid = bundled_child(app)
                return pid if pid is not None and owns_listener(pid, port) else None

            pid = eventually(ready, "Profiles Apply did not expose the installed Meow's owned listener", 15)
            connection = HTTPConnection("127.0.0.1", port, timeout=3)
            try:
                connection.request("GET", f"http://127.0.0.1:{origin.server_port}{mark}")
                reply = connection.getresponse()
                assert reply.status == 200 and reply.read() == body and seen.wait(2)
            finally:
                connection.close()
            assert ready() == pid, "HTTP probe did not retain the same bundled child"
            assert not any((fresh / "config").iterdir()) and profile.read_bytes() == payload
            print("Packaged sibling owns listener and answered DIRECT loopback HTTP 200.", flush=True)
            assert app.poll() is None and one_window(app) == int(win)
            wm_close(int(win))
            assert app.wait(timeout=12) == 0
            eventually(lambda: not Path(f"/proc/{pid}").exists(),
                       "Normal quit did not retire the installed Meow child", 12)
            eventually(lambda: port_refused(port), "Normal quit did not retire the listener", 3)
            assert not any((fresh / "config").iterdir()) and profile.read_bytes() == payload
            print("PASS: Profiles Apply used the packaged sibling, owned DIRECT HTTP 200, "
                  "and normal quit retired the child and listener; no preferences.", flush=True)
        finally:
            try:
                if win is not None and app.poll() is None:
                    wm_close(int(win))
                    try:
                        app.wait(timeout=4)
                    except sp.TimeoutExpired:
                        pass
                stop(app)
            finally:
                origin.shutdown()
                thread.join(timeout=3)


home = Path("/home/smoke")
assert os.getuid() > 0 and Path(os.environ["HOME"]) == home
assert os.environ["DISPLAY"].startswith(":") and Path(os.environ["XAUTHORITY"]).is_file()
assert "WAYLAND_DISPLAY" not in os.environ and "MEOW_BIN" not in os.environ
assert os.environ["DBUS_SESSION_BUS_ADDRESS"] == "unix:path=/run/no-session-bus"
assert os.environ["DBUS_SYSTEM_BUS_ADDRESS"] == "unix:path=/run/no-system-bus"
assert all(not Path(p).exists() for p in ("/run/user", "/dev/net", "/dev/dri"))
vulkan = sp.check_output(["vulkaninfo", "--summary"], text=True, timeout=18)
assert "PHYSICAL_DEVICE_TYPE_CPU" in vulkan, "a software Vulkan device is required"
print(vulkan, flush=True)

config = Path(os.environ["XDG_CONFIG_HOME"])
assert config == home / "config" and not any(config.iterdir())
width, height = 1120, 738
with WindowPixels() as pixels:
    pixels.verify_blank_control(width, height)
app = sp.Popen(["/usr/bin/meow-paw", "--page", "settings", "--locale", "en",
                "--no-preferences", "--no-tray"], cwd=home)
try:
    win = verified_window(app, width, height)
    assert app.poll() is None and one_window(app) == int(win)
    assert not child_ids(app.pid), "normal stopped Settings launch spawned a child"
    assert not any(config.iterdir()), "no-preferences launch wrote user config"
    wm_close(int(win))
    assert app.wait(timeout=12) == 0, "native close did not quit cleanly"
    assert not any(config.iterdir()), "native close wrote user config"
    print(f"PASS: installed {os.uname().machine} Paw rendered 1120x738 window, CPU Vulkan, clean native close; no core or preferences.", flush=True)
finally:
    stop(app)


if os.environ.get("PAW_SMOKE_BUNDLED_CORE") == "true":
    bundled_loopback(home, width, height)
