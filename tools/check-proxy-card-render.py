#!/usr/bin/env python3
"""Verify native Paw --fixture-proxies screenshots at the audit's 1x window sizes."""

import argparse
from itertools import groupby
import os
import shutil
import struct
import tempfile
import time
import subprocess
from pathlib import Path


def verify(image, dark, expected_size):
    with image.open("rb") as stream:
        header = stream.read(24)
    if header[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{image} is not a PNG")
    width, height = struct.unpack(">II", header[16:24])
    if (width, height) != expected_size:
        raise ValueError(f"{image}: expected {expected_size}, got {(width, height)}")
    converter = shutil.which("magick") or shutil.which("convert")
    if converter is None:
        raise RuntimeError("ImageMagick is required for pixel sampling")
    rgb = subprocess.check_output([converter, str(image), "-depth", "8", "rgb:-"])

    def pixel(x, y):
        offset = 3 * (y * width + x)
        return rgb[offset:offset + 3]

    colors = (["1d5678", "56c3ff", "192b39", "0b1720", "39d7ff"] if dark
              else ["c7e3f4", "006bb8", "ffffff", "eaf8ff", "005997"])
    selected, stripe, surface, canvas, metric = map(bytes.fromhex, colors)
    # Exclude sidebar and page controls. The sample has one selected node.
    pane_left = 204 if width >= 820 else 62
    spans = []
    for y in range(100, height):
        xs = [x for x in range(pane_left, width) if pixel(x, y) == selected]
        if len(xs) > 100:
            spans.append((y, xs[0], xs[-1]))
    if not spans:
        raise ValueError(f"{image}: selected route missing")
    top, bottom = spans[0][0], spans[-1][0] + 1
    left = min(first for _, first, _ in spans) - 3
    right = max(last for _, _, last in spans) + 1
    mid = (top + bottom) // 2
    columns = {520: 1, 640: 2, 1120: 3}[width]
    assert bottom - top == (40 if columns == 1 else 56), (image, top, bottom)
    # Scan below the corners and above the labels to measure whole card tracks.
    def on_card(x):
        return pixel(x, top + 6) in (surface, selected, stripe)

    tracks = [list(xs) for card, xs in groupby(range(pane_left, width), on_card) if card]
    tracks = [track for track in tracks if len(track) > 100]
    assert len(tracks) == columns, (image, "column count", len(tracks))
    for a, b in zip(tracks, tracks[1:]):
        assert b[0] - a[-1] - 1 == 8, (image, "column gap", a[-1], b[0])
        assert abs(len(a) - len(b)) <= 1, (image, "unequal tracks", len(a), len(b))

    assert [pixel(x, mid) for x in range(left, left + 4)] == [stripe] * 3 + [selected]
    assert pixel(left, top) == canvas and pixel(left, bottom - 1) == canvas
    assert any(pixel(x, y) == metric for x in range(right - 44, right - 10)
               for y in range(mid - 8, mid + 9)), f"{image}: colored latency missing"
    badge_border = bytes.fromhex("cccccc" if dark else "5d778d")
    # In a single column the badges follow the name, centered on the same line.
    badge_offset, badge_start = (11, left + 64) if columns == 1 else (30, left + 12)
    for edge in [top + badge_offset, top + badge_offset + 16]:
        line = [pixel(x, edge) for x in range(badge_start, right - 64)]
        strokes = [len(list(group)) for color, group in groupby(line) if color == badge_border]
        assert len([run for run in strokes if run >= 12]) == 2, f"{image}: two outlined badges missing"
    if columns == 1:
        neutral = pixel(right - 95, top - 30) == surface
    else:
        neutral = any(pixel(track[len(track) // 2], top + 6) == surface for track in tracks)
    assert neutral, f"{image}: neutral neighbor lost its card surface"
    print(f"{image.name}: {columns} column(s), selected {right-left}x{bottom-top}, stripe 3, two badges and colored latency")


def capture(binary, image, width, height, dark):
    """Run inside a dedicated Xvfb display with the built-in offline fixture."""
    with tempfile.TemporaryDirectory(prefix="paw-proxy-card-") as work:
        home = Path(work)
        runtime = home / "runtime"
        runtime.mkdir(mode=0o700)
        env = dict(os.environ, HOME=work, XDG_CONFIG_HOME=str(home / "config"),
                   XDG_CACHE_HOME=str(home / "cache"), XDG_DATA_HOME=str(home / "data"),
                   XDG_RUNTIME_DIR=str(runtime))
        env.pop("MEOW_BIN", None)
        env.pop("WAYLAND_DISPLAY", None)
        cmd = [str(binary.resolve()), "--no-preferences", "--no-tray", "--locale", "zh-CN",
               "--fixture-proxies", "--page", "proxies", "--screenshot", str(home / "render.png")]
        if dark:
            cmd.append("--dark-preview")
        with subprocess.Popen(cmd, env=env) as app:
            deadline = time.monotonic() + 10
            while app.poll() is None and time.monotonic() < deadline:
                ids = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(app.pid)],
                                     stdout=subprocess.PIPE, text=True).stdout.splitlines()
                if ids:
                    break
                time.sleep(.03)
            else:
                raise RuntimeError("Native fixture window did not appear")
            wid = ids[0]
            subprocess.run(["xdotool", "windowsize", "--sync", wid, str(width), str(height)], check=True)
            # Keep the cursor away from the cards when measuring their idle surfaces.
            subprocess.run(["xdotool", "mousemove", "--window", wid, "2", str(height - 4)], check=True)
            native = home / "native.png"
            last_error = "the window did not paint"
            while app.poll() is None and time.monotonic() < deadline:
                result = subprocess.run(["import", "-silent", "-window", wid, str(native)])
                if result.returncode == 0:
                    try:
                        verify(native, dark, (width, height))
                    except (ValueError, AssertionError) as error:
                        last_error = str(error)  # A resize may expose a partial frame.
                    else:
                        image.write_bytes(native.read_bytes())
                        # The X11 compositor has supplied the window image.
                        app.terminate()
                        return
                time.sleep(.07)
            if native.exists():
                image.write_bytes(native.read_bytes())
            raise RuntimeError(f"{image.name}: {last_error}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--capture", type=Path, metavar="VISUAL_TEST_BINARY",
                        help="capture offline native windows on the current private Xvfb display")
    args = parser.parse_args()
    if args.capture:
        args.directory.mkdir(parents=True, exist_ok=True)
    for theme in ["light", "dark"]:
        for dimensions in ["520x520", "640x600", "1120x738"]:
            image = args.directory / f"proxy-cards-{theme}-{dimensions}.png"
            width, height = map(int, dimensions.split("x"))
            if args.capture:
                capture(args.capture, image, width, height, theme == "dark")
            verify(image, theme == "dark", (width, height))
