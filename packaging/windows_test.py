"""Run on a disposable Windows runner with a fresh Asta profile."""
import csv
import json
import os
import statistics
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.request import Request, urlopen

import psutil
from websocket import create_connection


class Article(BaseHTTPRequestHandler):
    def do_GET(self):
        body = f"<title>Article {self.path}</title>" + "<p>Asta test article.</p>" * 100
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(body.encode())


def wait_for(check):
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        try:
            result = check()
            if result:
                return result
        except OSError:
            pass
        time.sleep(0.2)
    raise TimeoutError("Browser did not reach the expected state")


def evaluate(socket, expression):
    socket.send(json.dumps({"id": 1, "method": "Runtime.evaluate",
                            "params": {"expression": expression, "returnByValue": True}}))
    while True:
        reply = json.loads(socket.recv())
        if reply.get("id") == 1:
            if "error" in reply or "exceptionDetails" in reply["result"]:
                raise RuntimeError(reply)
            return reply["result"]["result"].get("value")


def private_mib(root):
    total = root.memory_info().private
    for child in root.children(recursive=True):
        try:
            total += child.memory_info().private
        except psutil.NoSuchProcess:
            continue
    return total / 2**20


def measure(asta, base, profile):
    port = 9222 if asta else 9223
    api = f"http://127.0.0.1:{port}/json"
    flag = f"--remote-debugging-port={port}"
    env = os.environ.copy()
    if asta:
        env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = flag
        cmd = [str(Path(env["LOCALAPPDATA"]) / "Programs/Asta/asta.exe")]
    else:
        cmd = [str(Path(env["ProgramFiles"]) / "Google/Chrome/Application/chrome.exe"),
               flag, "--no-first-run", "--no-default-browser-check",
               f"--user-data-dir={profile}", base + "/1"]

    def pages():
        if root.poll() is not None:
            raise RuntimeError(f"Browser exited with code {root.returncode}")
        with urlopen(api + "/list", timeout=3) as response:
            targets = json.load(response)
            return [p for p in targets if p["type"] in ("page", "webview", "other") and "webSocketDebuggerUrl" in p]

    root = psutil.Popen(cmd, env=env)
    samples = {}
    bar = None
    try:
        if asta:
            page = wait_for(pages)[0]
            bar = create_connection(page["webSocketDebuggerUrl"], suppress_origin=True, timeout=10)
            wait_for(lambda: evaluate(bar, "typeof send === 'function' && !!document.querySelector('.tab')"))
        for n in range(1, 11):
            url = f"{base}/{n}"
            if asta:
                if n > 1:
                    evaluate(bar, "send('new')")
                    wait_for(lambda: evaluate(bar, "document.querySelectorAll('.tab').length") == n)
                evaluate(bar, f"send('go {url}')")
                wait_for(lambda: evaluate(bar, "document.querySelector('.selected button').title")
                         == f"Article /{n}")
            elif n > 1:
                urlopen(Request(api + "/new?" + url, method="PUT"), timeout=5).close()
            wait_for(lambda: any(p["url"] == url and p["title"] == f"Article /{n}" for p in pages()))
            if n in (1, 5, 10):
                time.sleep(5)
                readings = []
                for _ in range(5):
                    readings.append(private_mib(root))
                    time.sleep(0.5)
                samples[n] = round(statistics.median(readings), 1)
        if asta:
            evaluate(bar, "send('select 0')")
            wait_for(lambda: evaluate(bar, "document.querySelector('#address').value") == base + "/1")
        return samples
    except Exception:
        if root.is_running():
            print("Processes:", [p.name() for p in root.children(recursive=True)])
            try:
                print("Targets:", urlopen(api + "/list", timeout=2).read()[:800])
            except OSError as err:
                print(err)
        raise
    finally:
        if bar:
            bar.close()
        if root.is_running():
            processes = root.children(recursive=True) + [root]
            for process in processes:
                try:
                    process.kill()
                except psutil.NoSuchProcess:
                    pass
            psutil.wait_procs(processes, timeout=5)


if __name__ == "__main__":
    with ThreadingHTTPServer(("127.0.0.1", 0), Article) as server, tempfile.TemporaryDirectory() as tmp:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        base = f"http://127.0.0.1:{server.server_port}"
        try:
            asta = measure(True, base, tmp)
            chrome = measure(False, base, tmp)
        finally:
            server.shutdown()
    with open("dist/memory.csv", "w", newline="") as out, open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
        writer = csv.writer(out)
        writer.writerow(["tabs", "asta_private_mib", "chrome_private_mib"])
        print("### Private bytes (MiB)\n|Tabs|Asta|Chrome|\n|---|---|---|", file=summary)
        for count in asta:
            print(f"{count} tabs: Asta {asta[count]} MiB, Chrome {chrome[count]} MiB")
            writer.writerow([count, asta[count], chrome[count]])
            print(f"|{count}|{asta[count]}|{chrome[count]}|", file=summary)
