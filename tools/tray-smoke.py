#!/usr/bin/env python3
"""Run inside dbus-run-session and Xvfb; all inspected PIDs are test-owned."""
import ctypes as c
import hashlib
import os
from pathlib import Path
import socket
import subprocess as sp
import tempfile
import time

from x11_smoke import activate, child_ids, eventually, item_ready, one_window, output, running_ports, stop, windows, wm_close


def fixture_port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return str(listener.getsockname()[1])


with tempfile.TemporaryDirectory(prefix="paw-tray-smoke-") as directory:
    profile = Path(directory) / "isolated.yaml"
    profile.write_text("mode: rule\nipv6: false\ndns: {enable: false}\nrules: ['MATCH,DIRECT']\n")
    native = Path("target/debug/meow-paw")
    fake_tray = Path("target/debug/examples/tray_test_watcher")
    for running in [False, True]:
        if running and not os.environ.get("MEOW_BIN"):
            continue
        watcher = sp.Popen([fake_tray])
        flags = ["--profile", str(profile), "--mixed-port", fixture_port(), "--start"] if running else []
        app = sp.Popen([native, "--no-preferences", *flags])
        try:
            first = eventually(lambda: one_window(app), "initial window")
            service = f"org.kde.StatusNotifierItem-{app.pid}-1"
            eventually(lambda: item_ready(service), "SNI registration")
            assert '"Active"' in output("busctl", "--user", "get-property", service,
                                        "/StatusNotifierItem", "org.kde.StatusNotifierItem", "Status")
            ports = eventually(lambda: running_ports(app), "running managed engine") if running else None
            time.sleep(.4)
            wm_close(first)
            eventually(lambda: not windows(app), "first native window closed")
            assert app.poll() is None, "tray must retain application"
            if running:
                assert running_ports(app) == ports
            activate(service)
            reopened = eventually(lambda: one_window(app), "tray opens window")
            for _ in range(3):
                activate(service)
            time.sleep(.5)
            assert windows(app) == [reopened], "duplicate Paw window"
            if running:
                assert running_ports(app) == ports, "managed listeners changed"
            wm_close(reopened)
            eventually(lambda: not windows(app), "reopened window closed")
            stop(watcher)
            fallback = eventually(lambda: one_window(app), "window recovery after tray disappears")
            wm_close(fallback)
            eventually(lambda: app.poll() is not None, "last-window exit without host")
            assert app.returncode == 0, app.returncode
            print(f"SNI reopen, duplicate guard and host-loss recovery: {'running' if running else 'stopped'}", flush=True)
        finally:
            stop(app)
            stop(watcher)


def menu_call(service, method, *args):
    completed = sp.run(
        ["busctl", "--user", "--", "call", service, "/MenuBar", "com.canonical.dbusmenu", method, *args],
        capture_output=True,
        text=True,
        timeout=3,
    )
    assert completed.returncode == 0, (method, completed.stderr)
    return completed.stdout.strip()


def click_menu(service, item):
    menu_call(service, "Event", "isvu", str(item), "clicked", "s", "", "0")


with tempfile.TemporaryDirectory(prefix="paw-tray-menu-") as directory:
    profile = Path(directory) / "isolated.yaml"
    profile.write_text("mode: rule\nipv6: false\ndns: {enable: false}\nrules: ['MATCH,DIRECT']\n")
    flags = ["--profile", str(profile), "--mixed-port", fixture_port(), "--start"] if os.environ.get("MEOW_BIN") else []
    watcher = sp.Popen(["target/debug/examples/tray_test_watcher"])
    app = sp.Popen(["target/debug/meow-paw", "--no-preferences", "--locale", "zh-CN", *flags])
    try:
        first = eventually(lambda: one_window(app), "initial menu test window")
        service = f"org.kde.StatusNotifierItem-{app.pid}-1"
        eventually(lambda: item_ready(service), "menu item registration")
        assert output("busctl", "--user", "get-property", service, "/StatusNotifierItem",
                      "org.kde.StatusNotifierItem", "Menu") == 'o "/MenuBar"'
        layout = menu_call(service, "GetLayout", "iias", "0", "-1", "0")
        assert layout.startswith("u(ia{sv}av) "), layout
        for label in ("显示", "退出"):
            # busctl's text output can escape non-ASCII bytes regardless of locale.
            escaped = "".join(f"\\{byte:03o}" for byte in label.encode())
            assert label in layout or escaped in layout, layout
        if flags:
            eventually(lambda: running_ports(app), "running engine before menu command")
        children = child_ids(app.pid)
        if flags:
            assert children, "expected a tracked managed engine"
        time.sleep(.4)
        wm_close(first)
        eventually(lambda: not windows(app), "menu test window hidden")
        assert app.poll() is None, "tray must retain app"
        click_menu(service, 1)
        eventually(lambda: one_window(app), "Show via DBusMenu reopens the window")
        if flags:
            assert child_ids(app.pid) == children, "Show should retain the same managed engine"
        click_menu(service, 2)
        assert app.wait(timeout=10) == 0, app.returncode
        eventually(lambda: all(not Path(f"/proc/{pid}").exists() for pid in children),
                   "Quit via DBusMenu reaps the managed engine")
        print("SNI localized menu layout, Show and clean Quit: passed", flush=True)
    finally:
        stop(app)
        stop(watcher)


class PagePixels:
    """Compare a page's settled client content, not its window title/decorations."""

    def __enter__(self):
        self.x = c.CDLL("libX11.so.6")
        ptr, integer, unsigned, xid = c.c_void_p, c.c_int, c.c_uint, c.c_ulong
        for name, restype, args in (
            ("XOpenDisplay", ptr, (c.c_char_p,)),
            ("XCloseDisplay", integer, (ptr,)),
            ("XGetImage", ptr, (ptr, xid, integer, integer, unsigned, unsigned, xid, integer)),
            ("XGetPixel", xid, (ptr, integer, integer)),
            ("XDestroyImage", integer, (ptr,)),
        ):
            fn = getattr(self.x, name)
            fn.restype, fn.argtypes = restype, args
        self.display = self.x.XOpenDisplay(None)
        assert self.display
        return self

    def __exit__(self, *_exc):
        self.x.XCloseDisplay(self.display)

    def fingerprint(self, window):
        # Ignore the changing tray/sidebar badge and the async branding icon
        # above the empty-state text. Observe the rendered main panel of the
        # actual same-version direct route at the same fixed viewport.
        width, height = 750, 335
        image = self.x.XGetImage(self.display, window, 226, 166, width, height, -1, 2)
        assert image, "could not sample the owned native client"
        try:
            pixels = [
                self.x.XGetPixel(image, x, y) & 0xFFFFFF
                for y in range(0, height, 3) for x in range(0, width, 3)
            ]
        finally:
            self.x.XDestroyImage(image)
        if len(set(pixels)) <= 12:
            return None  # No stable rendered content yet.
        return hashlib.sha256(bytes().join(p.to_bytes(3, "little") for p in pixels)).hexdigest()


def fixed_window(app):
    win = eventually(lambda: one_window(app), "test-owned destination window")
    assert int(output("xdotool", "getwindowpid", str(win))) == app.pid
    sp.run(["xdotool", "windowsize", "--sync", str(win), "1120", "738"], check=True, timeout=5)
    geometry = dict(line.split("=", 1) for line in
                    output("xdotool", "getwindowgeometry", "--shell", str(win)).splitlines())
    assert (geometry["WIDTH"], geometry["HEIGHT"]) == ("1120", "738"), geometry
    return win


def destination_smoke():
    with tempfile.TemporaryDirectory(prefix="paw-tray-destination-") as tmp, PagePixels() as pixels:
        home = Path(tmp)
        env = {**os.environ, "HOME": tmp}
        for name in ("CONFIG", "DATA", "CACHE", "STATE"):
            folder = home / name.lower()
            folder.mkdir(mode=0o700)
            env[f"XDG_{name}_HOME"] = str(folder)

        def launch(page, *, with_tray):
            flags = ["--no-preferences", "--locale", "en", "--page", page]
            if not with_tray:
                flags.append("--no-tray")
            return sp.Popen(["target/debug/meow-paw", *flags], env=env)

        def reference(page):
            app = launch(page, with_tray=False)
            try:
                win = fixed_window(app)
                old, repeats = None, 0

                def settled():
                    nonlocal old, repeats
                    current = pixels.fingerprint(win)
                    repeats = repeats + 1 if current is not None and old == current else 0
                    old = current
                    return current if repeats >= 3 else None

                result = eventually(settled, f"stable direct {page} render")
                wm_close(win)
                assert app.wait(8) == 0
                return result
            finally:
                stop(app)

        reference_pages = {page: reference(page) for page in ("home", "proxies", "settings")}
        assert len(set(reference_pages.values())) == len(reference_pages)

        def rendered(win, page):
            eventually(lambda: pixels.fingerprint(win) == reference_pages[page],
                       f"tray command produced the rendered {page} route")

        watcher = sp.Popen(["target/debug/examples/tray_test_watcher"])
        app = None
        try:
            app = launch("home", with_tray=True)
            service = f"org.kde.StatusNotifierItem-{app.pid}-1"
            win = fixed_window(app)
            eventually(lambda: item_ready(service), "destination SNI registration")
            rendered(win, "home")
            layout = menu_call(service, "GetLayout", "iias", "0", "-1", "0")
            assert all(f'"{label}"' in layout for label in ("Proxies", "Settings"))
            menu_call(service, "Event", "isvu", "3", "hovered", "s", "", "0")
            time.sleep(.5)
            rendered(win, "home")
            for item, page, other_item, other_page in (
                (4, "settings", 3, "proxies"),
                (3, "proxies", 4, "settings"),
            ):
                wm_close(win)
                eventually(lambda: not windows(app), "destination window hidden")
                assert app.poll() is None
                click_menu(service, item)
                reopened = fixed_window(app)
                assert reopened != win
                rendered(reopened, page)
                click_menu(service, other_item)
                rendered(reopened, other_page)
                click_menu(service, other_item)
                rendered(reopened, other_page)
                assert windows(app) == [reopened], "tray destinations duplicated the window"
                win = reopened
            assert not child_ids(app.pid), "navigation started a core without a profile"
            click_menu(service, 2)
            assert app.wait(10) == 0 and not windows(app)
            assert not any((home / "config").iterdir()), "tray navigation wrote preferences"
            print("SNI destinations render actual Proxies/Settings hidden and visible; single window, clean Quit", flush=True)
        finally:
            if app is not None:
                stop(app)
            stop(watcher)


destination_smoke()
