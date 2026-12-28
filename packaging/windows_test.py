"""Run only on a disposable Windows runner with a fresh Asta profile."""
import csv
import ctypes
import os
import statistics
import tempfile
import threading
import time
from ctypes import wintypes
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import psutil


class Article(BaseHTTPRequestHandler):
    def do_GET(self):
        body = f"<title>Article {self.path}</title>" + "<p>Asta test article.</p>" * 100
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(body.encode())
        self.server.loaded.add(self.path)


def titles(pid):
    user = ctypes.windll.user32
    names = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def collect(window, _):
        owner = wintypes.DWORD()
        handle = wintypes.HWND(window)
        user.GetWindowThreadProcessId(handle, ctypes.byref(owner))
        if owner.value == pid and user.IsWindowVisible(handle):
            name = ctypes.create_unicode_buffer(256)
            user.GetWindowTextW(handle, name, len(name))
            names.append(name.value)
        return True

    user.EnumWindows(collect, 0)
    return names


def private_mib(root):
    total = root.memory_info().private
    for child in root.children(recursive=True):
        try:
            total += child.memory_info().private
        except psutil.NoSuchProcess:
            continue
    return total / 2**20


def measure(asta, server, count, profile):
    name = "Asta" if asta else "Chrome"
    paths = [f"/{name}/{count}/{i}" for i in range(count)]
    urls = [f"http://127.0.0.1:{server.server_port}{path}" for path in paths]
    if asta:
        cmd = [str(Path(os.environ["LOCALAPPDATA"]) / "Programs/Asta/asta.exe")]
    else:
        cmd = [str(Path(os.environ["ProgramFiles"]) / "Google/Chrome/Application/chrome.exe"),
               "--no-first-run", "--no-default-browser-check", f"--user-data-dir={profile}"]
    root = psutil.Popen(cmd + urls)
    try:
        for _ in range(180):
            if root.poll() is not None:
                raise RuntimeError(f"{name} exited with code {root.returncode}")
            windows = titles(root.pid)
            if server.loaded.issuperset(paths) and any(f"Article /{name}/{count}/" in w for w in windows):
                break
            time.sleep(0.25)
        else:
            raise TimeoutError((windows, set(paths) - server.loaded))
        time.sleep(5)
        readings = []
        for _ in range(5):
            readings.append(private_mib(root))
            time.sleep(0.5)
        return round(statistics.median(readings), 1)
    finally:
        if root.is_running():
            processes = root.children(recursive=True) + [root]
            for process in processes:
                try:
                    process.kill()
                except psutil.NoSuchProcess:
                    pass
            psutil.wait_procs(processes, timeout=5)


def benchmark(server):
    with open("dist/memory.csv", "w", newline="") as out, open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
        writer = csv.writer(out)
        writer.writerow(["tabs", "asta_private_mib", "chrome_private_mib"])
        print("### Private bytes (MiB)\n|Tabs|Asta|Chrome|\n|---|---|---|", file=summary)
        for count in (1, 5, 10):
            asta = measure(True, server, count, None)
            with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
                chrome = measure(False, server, count, profile)
            print(f"{count} tabs: Asta {asta} MiB, Chrome {chrome} MiB")
            writer.writerow([count, asta, chrome])
            print(f"|{count}|{asta}|{chrome}|", file=summary)


if __name__ == "__main__":
    with ThreadingHTTPServer(("127.0.0.1", 0), Article) as server:
        server.loaded = set()
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            benchmark(server)
        finally:
            server.shutdown()
