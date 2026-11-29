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

    def action_center_y(self, window, x, top, bottom):
        # The semantic secondary buttons use this light-blue fill and hover
        # tint. At x, a label may interrupt it, but the button still spans
        # one contiguous row. Reject faint decoration or multiple rows.
        image = self.x.XGetImage(self.display, window, x, top, 1, bottom - top, -1, 2)
        assert image, "cannot sample the rendered session action"
        try:
            fill = [
                y for y in range(bottom - top)
                if self.x.XGetPixel(image, 0, y) & 0xFFFFFF in (0xE8F1FF, 0xD8E7FF)
            ]
            if len(fill) < 12 or not 18 <= fill[-1] - fill[0] <= 35:
                return None
            return top + (fill[0] + fill[-1]) // 2
        finally:
            self.x.XDestroyImage(image)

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


def click_settings(win):
    # The wide sidebar's Settings destination, in a fixed English viewport.
    sp.run(["xdotool", "windowfocus", "--sync", win], check=True, timeout=4)
    sp.run(["xdotool", "mousemove", "--window", win, "76", "445", "click", "1"],
           check=True, timeout=4)


def click_session_action(win, stopping):
    # English Settings, fixed 1120x738. Only the first row of the Meow
    # engine card is eligible, above the executable and port controls.
    # The private bus cannot change the preceding System card's layout.
    x, top, bottom = 590, 493, 552
    phase = "Stop" if stopping else "Start"
    sp.run(["xdotool", "windowfocus", "--sync", win], check=True, timeout=4)
    with WindowPixels() as pixels:
        y = eventually(lambda: pixels.action_center_y(int(win), x, top, bottom),
                       f"rendered Settings engine {phase} in its first row", 8)
    print(f"Clicking rendered Settings {phase} at ({x}, {y}).", flush=True)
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
        app = sp.Popen(["/usr/bin/meow-paw", "--page", "home", "--locale", "en",
                        "--no-preferences", "--no-tray", "--profile", str(profile),
                        "--mixed-port", str(port)], cwd=fresh, env=env)
        win = None
        try:
            win = verified_window(app, width, height)
            assert not child_ids(app.pid) and port_refused(port) and not seen.is_set()
            click_settings(win)
            click_session_action(win, stopping=False)

            def ready():
                pid = bundled_child(app)
                return pid if pid is not None and owns_listener(pid, port) else None

            pid = eventually(ready, "Start did not expose the installed Meow's owned listener", 15)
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
            click_session_action(win, stopping=True)
            eventually(lambda: not Path(f"/proc/{pid}").exists(),
                       "Stop did not retire the installed Meow child", 12)
            assert not child_ids(app.pid), "Stop left a child attached to Paw"
            print("Stop retired the exact packaged child.", flush=True)
            eventually(lambda: port_refused(port), "Stop did not retire the listener", 3)
            print("The retired loopback listener refused a new connection.", flush=True)
            assert app.poll() is None and one_window(app) == int(win)
            assert not any((fresh / "config").iterdir()) and profile.read_bytes() == payload
            wm_close(int(win))
            assert app.wait(timeout=12) == 0
            assert not any((fresh / "config").iterdir())
            print("PASS: Settings Start used packaged sibling, owned loopback DIRECT HTTP 200, "
                  "Settings Stop retired child and listener; no preferences.", flush=True)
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
