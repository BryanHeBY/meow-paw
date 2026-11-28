"""Exercise the real installed Paw launcher with a private software-only X11 server."""
from collections import Counter
import ctypes as c
import os
from pathlib import Path
import subprocess as sp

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
    assert app.poll() is None and one_window(app) == int(win)
    assert not child_ids(app.pid), "normal stopped Settings launch spawned a child"
    assert not any(config.iterdir()), "no-preferences launch wrote user config"
    wm_close(int(win))
    assert app.wait(timeout=12) == 0, "native close did not quit cleanly"
    assert not any(config.iterdir()), "native close wrote user config"
    print(f"PASS: installed {os.uname().machine} Paw rendered 1120x738 window, CPU Vulkan, clean native close; no core or preferences.", flush=True)
finally:
    stop(app)
