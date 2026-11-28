"""Exercise the real installed Paw launcher with a private software-only X11 server."""
import os
from pathlib import Path
import subprocess as sp
import time

from x11_smoke import child_ids, eventually, one_window, output, stop, wm_close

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
app = sp.Popen(["/usr/bin/meow-paw", "--page", "settings", "--locale", "en",
                "--no-preferences", "--no-tray"], cwd=home)
try:
    win = str(eventually(lambda: one_window(app), "mapped installed Paw window", 18))
    assert int(output("xdotool", "getwindowpid", win)) == app.pid
    assert output("xdotool", "getwindowname", win) == "Meow Paw"
    assert Path(f"/proc/{app.pid}/exe").samefile("/usr/lib/meow-paw/meow-paw")
    sp.run(["xdotool", "windowsize", "--sync", win, "1120", "738"], check=True, timeout=5)
    geometry = dict(line.split("=", 1) for line in output(
        "xdotool", "getwindowgeometry", "--shell", win
    ).splitlines())
    assert (geometry["WIDTH"], geometry["HEIGHT"]) == ("1120", "738"), geometry
    time.sleep(.7)
    assert app.poll() is None and one_window(app) == int(win)
    assert not child_ids(app.pid), "normal stopped Settings launch spawned a child"
    assert not any(config.iterdir()), "no-preferences launch wrote user config"
    wm_close(int(win))
    assert app.wait(timeout=12) == 0, "native close did not quit cleanly"
    assert not any(config.iterdir()), "native close wrote user config"
    print(f"PASS: installed {os.uname().machine} Paw 1120x738 window, CPU Vulkan, clean native close; no core or preferences.", flush=True)
finally:
    stop(app)
