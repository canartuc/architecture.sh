#!/usr/bin/env python3
"""Measure the dashboard through a PTY and a separate fixture run. No model calls."""

import fcntl
import json
import os
import pathlib
import platform
import pty
import re
import select
import statistics
import struct
import subprocess
import sys
import termios
import time

exe = pathlib.Path(
    sys.argv[1] if len(sys.argv) > 1 else "target/release/archsh"
).resolve()
frame_end = b"\x1b[0m\x1b[?25l"
theme = os.environ.get("ARCHSH_THEME", "catppuccin")


def start(project=None, key=""):
    fd, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 36, 120, 0, 0))
    t = time.perf_counter()
    args = [exe, "--theme", theme, "--font", "terminal"] + (
        ["resume", key] if project else ["demo"]
    )
    env = project.env if project else dict(os.environ, TERM="xterm-256color")
    p = subprocess.Popen(
        args,
        stdin=slave,
        stdout=slave,
        stderr=slave,
        env=env,
        cwd=project.repo if project else None,
    )
    os.close(slave)
    data = read(fd, frame_end)
    assert b"detach" in data
    return fd, p, (time.perf_counter() - t) * 1000


def read(fd, marker=None, data=b""):
    until = time.monotonic() + 3
    while time.monotonic() < until:
        if select.select([fd], [], [], 0.2)[0]:
            block = os.read(fd, 65536)
            if b"\x1b[6n" in block:
                os.write(fd, b"\x1b[1;1R")
            data += block
            if marker is None or marker in data:
                return data
    raise RuntimeError(data[-300:])


def close(fd, p):
    os.write(fd, b"q")
    cutoff = time.monotonic() + 3
    while time.monotonic() < cutoff:
        pid, status, usage = os.wait4(p.pid, os.WNOHANG)
        if pid:
            break
        if select.select([fd], [], [], 0.01)[0]:
            try:
                os.read(fd, 65536)
            except OSError:
                pass
    else:
        p.kill()
        p.wait()
        raise RuntimeError("UI exit timeout")
    p.returncode = os.waitstatus_to_exitcode(status)
    os.close(fd)
    assert p.returncode == 0
    return usage.ru_maxrss / (1024**2 if platform.system() == "Darwin" else 1024)


def sample(p):
    data = subprocess.check_output(["ps", "-Ao", "pid=,ppid=,rss=,time="], text=True)
    stats = []
    for line in data.splitlines():
        pid, parent, rss, clock = line.split()
        t = 0
        for part in clock.split(":"):
            t = t * 60 + float(part)
        stats.append((int(pid), int(parent), int(rss), t))
    ids = {p.pid}
    for _ in range(10):
        ids.update(pid for pid, parent, _, _ in stats if parent in ids)
    own = next(it for it in stats if it[0] == p.pid)
    return (
        own[2] / 1024,
        own[3],
        sum(rss for pid, _, rss, _ in stats if pid in ids) / 1024,
        len(ids),
    )


def measure():
    first = []
    peak = []
    for _ in range(11):
        fd, p, ms = start()
        first.append(ms)
        peak.append(close(fd, p))
    fd, p, _ = start()
    try:
        time.sleep(0.2)
        _, cpu0, _, _ = sample(p)
        begin = time.monotonic()
        time.sleep(10)
        rss, cpu1, total, n = sample(p)
        idle = 100 * (cpu1 - cpu0) / (time.monotonic() - begin)
        lat = []
        complete = []
        for i in range(100):
            while select.select([fd], [], [], 0.002)[0]:
                os.read(fd, 65536)
            now = time.perf_counter()
            os.write(fd, b"2" if i % 2 == 0 else b"3")
            data = read(fd)
            lat.append((time.perf_counter() - now) * 1000)
            if frame_end not in data:
                read(fd, frame_end, data)
            complete.append((time.perf_counter() - now) * 1000)
    finally:
        peak.append(close(fd, p))
    return {
        "host": platform.platform(),
        "terminal": "120x36 PTY",
        "theme": theme,
        "warm_first_paint_ms": statistics.median(first[1:]),
        "idle_core_percent": idle,
        "idle_rss_mib": rss,
        "peak_rss_mib": max(peak),
        "key_to_first_output_ms_p95": sorted(lat)[94],
        "key_to_complete_frame_ms_p95": sorted(complete)[94],
        "tree_idle_rss_mib": total,
        "tree_processes": n,
    }


def busy():
    # Use the same PATH-isolated subprocess fixtures as the acceptance suite.
    sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "tests"))
    os.environ["ARCHSH_EXE"] = str(exe)
    from e2e import Project

    project = Project()
    try:
        project.env["FIXTURE"] = "ok"
        key = project.run("plan", "claude", "Measure a local fixture run").strip()
        # A terminal repaint can skip unchanged digits. Read the fixture's
        # challenge from the complete review before measuring the repaint.
        review = project.run("review", key)
        code = re.search(r"^Digest ([0-9a-f]{8})[0-9a-f]{56}$", review, re.MULTILINE)
        assert code
        fd, p, _ = start(project, key)
        try:
            os.write(fd, b"a")
            read(fd, frame_end)
            os.write(fd, code[1].encode() + b"\r")
            deadline = time.monotonic() + 70
            next_check = time.monotonic() + 0.5
            data = b""
            samples = []
            while time.monotonic() < deadline:
                samples.append(sample(p))
                if select.select([fd], [], [], 0.05)[0]:
                    data = (data + os.read(fd, 65536))[-32768:]
                if time.monotonic() >= next_check:
                    if project.state(key)["phase"] in ["Ready", "Blocked"]:
                        break
                    next_check = time.monotonic() + 0.5
            assert project.state(key)["phase"] == "Ready", data[-600:]
        finally:
            peak = close(fd, p)
        return {
            "samples": len(samples),
            "peak_observed_processes": max(i[3] for i in samples),
            "peak_sampled_tree_rss_mib": max(i[2] for i in samples),
            "dashboard_peak_rss_mib": peak,
        }
    finally:
        project.close()


if __name__ == "__main__":
    print(json.dumps({"offline": measure(), "fixture_run": busy()}, indent=2))
