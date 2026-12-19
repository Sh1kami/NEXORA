"""Run the public GitHub update channel on Windows with a disposable profile."""
import argparse
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import time
from urllib.request import ProxyHandler, Request, build_opener, urlopen
from zipfile import ZipFile

from smoke_windows import (Desktop, bind, check, enum_callback, enumerate_windows, kernel, pid_for_window,
                           post_message, run_app, seed_upgrade_state, verify_upgrade_state,
                           user, window_title, window_visible, w, c)

REPOSITORY = "Sh1kami/NEXORA"
EXECUTABLES = {"Nexora.exe", "update.exe", "update-recovery.exe"}


class RunnerDesktop(Desktop):
    def __enter__(self):
        assert os.environ.get("GITHUB_ACTIONS") == "true", "Runner desktop is only for hosted GitHub Actions"
        thread = bind(kernel, "GetCurrentThreadId", w.DWORD)()
        self.handle = bind(user, "GetThreadDesktop", w.HANDLE, w.DWORD)(thread)
        check(self.handle)
        self.name = None
        return self

    def __exit__(self, *_):
        pass


def fetch(url):
    with urlopen(Request(url, headers={"User-Agent": "NEXORA-production-update-QA"}), timeout=45) as response:
        return response.read(125_000_001)


def release(tag):
    result = json.loads(fetch(f"https://api.github.com/repos/{REPOSITORY}/releases/tags/v{tag}"))
    assert not result["draft"]
    return result


def asset(info, name):
    item, = [entry for entry in info["assets"] if entry["name"] == name]
    address = f"https://github.com/{REPOSITORY}/releases/download/{info['tag_name']}/{name}"
    assert item["browser_download_url"] == address
    payload = fetch(address)
    assert len(payload) == item["size"], name
    if item.get("digest"):
        assert item["digest"] == "sha256:" + hashlib.sha256(payload).hexdigest(), name
    return payload


def windows(desktop):
    found = []
    @enum_callback
    def collect(hwnd, _):
        if window_visible(hwnd):
            title = c.create_unicode_buffer(256)
            pid = w.DWORD()
            window_title(hwnd, title, len(title))
            pid_for_window(hwnd, c.byref(pid))
            found.append((title.value, hwnd, pid.value))
        return True
    enumerate_windows(desktop.handle, collect, 0)
    return found


def wait_until(find, seconds, reason):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        result = find()
        if result:
            return result
        time.sleep(.12)
    raise TimeoutError(reason)


def check_cdp(port):
    try:
        with build_opener(ProxyHandler({})).open(f"http://127.0.0.1:{port}/json/version", timeout=.5) as response:
            return json.load(response)
    except OSError:
        return None


def node_ui(port, phase, version, output):
    script = Path(__file__).with_name("live_update_ui.mjs")
    result = subprocess.run(["node", script, str(port), phase, version, output],
                            capture_output=True, encoding="utf-8", timeout=95,
                            creationflags=subprocess.CREATE_NO_WINDOW)
    if result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    print(result.stdout.strip(), flush=True)


def ui(port, title_handle, phase, version, output, runner):
    try:
        wait_until(lambda: check_cdp(port), 10 if runner else 25, "WebView2 CDP unavailable")
    except TimeoutError:
        if not runner:
            raise
        script = Path(__file__).with_name("live_update_uia.ps1")
        result = subprocess.run(["pwsh", "-NoProfile", "-NonInteractive", "-File", script,
                                 "-Handle", str(title_handle), "-Phase", phase, "-Version", version],
                                capture_output=True, encoding="utf-8", timeout=75,
                                creationflags=subprocess.CREATE_NO_WINDOW)
        if result.returncode:
            raise RuntimeError(result.stdout + result.stderr)
        print(result.stdout.strip(), flush=True)
    else:
        node_ui(port, phase, version, output)


def command(exe, *args):
    return json.loads(subprocess.check_output([exe, *args], encoding="utf-8", timeout=40,
                                              creationflags=subprocess.CREATE_NO_WINDOW))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("stable")
    parser.add_argument("preview")
    parser.add_argument("output", type=Path)
    parser.add_argument("--runner-desktop", action="store_true")
    args = parser.parse_args()
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    root = output / "installation"
    root.mkdir()
    stable, preview = release(args.stable), release(args.preview)
    assert preview["prerelease"] and args.stable!=args.preview
    portable_name = f"NEXORA-Portable-{args.stable}.zip"
    if any(item["name"] == portable_name for item in stable["assets"]):
        portable = output / "stable-portable.zip"
        portable.write_bytes(asset(stable, portable_name))
        with ZipFile(portable) as archive:
            assert set(archive.namelist()) == EXECUTABLES
            for name in EXECUTABLES:
                (root / name).write_bytes(archive.read(name))
    else:
        for name in EXECUTABLES:
            (root / name).write_bytes(asset(stable, name))
    exe = root / "Nexora.exe"
    updater = root / "update.exe"
    old = command(updater, "--check")
    assert old["current_version"] == args.stable and old["status"] == "up_to_date", old
    offer = command(updater, "--check", "--preview")
    assert offer["status"] == "update_available" and offer["latest_version"] == args.preview, offer
    expected = json.loads(asset(preview, "update-manifest.json"))
    assert expected["version"] == args.preview
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    environment = {"LOCALAPPDATA": str(output / "appdata"),
                   "WEBVIEW2_USER_DATA_FOLDER": str(output / "webview"),
                   "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": f"--remote-debugging-port={port}"}
    with (RunnerDesktop() if args.runner_desktop else Desktop()) as desktop:
        run_app(desktop, exe, environment={"LOCALAPPDATA": environment["LOCALAPPDATA"],
                                         "WEBVIEW2_USER_DATA_FOLDER": str(output / "fixture-webview")}, measure=False)
        database = root / "nexora-data" / "ledger.sqlite3"
        baseline = seed_upgrade_state(database)
        values = {"updates_preview": "1", "updates_start": "1", "cloud_disabled": "1",
                  "game_processes": "nexora-live-update-fixture-only.exe", "ui_effects": "minimal"}
        if stable['prerelease']:
            values.update(ui_locale='ru',cloud_prompt_dismissed='1')
        with closing(sqlite3.connect(database)) as db, db:
            db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", values.items())
        with desktop.start(exe, environment=environment) as old_process:
            original_window = wait_until(lambda: old_process.windows().get("NEXORA"), 25, "Startup window unavailable")
            ui(port, original_window, "install", args.preview, output, args.runner_desktop)
            wait_until(lambda: any(title == "NEXORA Updater" for title, _, _ in windows(desktop)),
                       20, "Independent updater window not shown")
            old_process.wait(150000)
            print("Original NEXORA exited while its independent updater was active", flush=True)
            def relaunched():
                return next(((hwnd, pid) for title, hwnd, pid in windows(desktop)
                             if title == "NEXORA" and pid != old_process.pid), None)
            new_window, pid = wait_until(relaunched, 85, "NEXORA did not restart after verifying the update")
            try:
                ui(port, new_window, "success", args.preview, output, args.runner_desktop)
                for item in expected["files"]:
                    assert hashlib.sha256((root / item["path"]).read_bytes()).hexdigest() == item["sha256"]
                status = command(updater, "--history")
                assert status["current_version"] == args.preview, status
                transaction = status["history"][0]
                assert (transaction["from"], transaction["to"], transaction["result"]) == (
                    args.stable, args.preview, "updated"), status
                verify_upgrade_state(database, baseline)
                with closing(sqlite3.connect(database)) as db:
                    settings = dict(db.execute("SELECT key,value FROM local_settings"))
                assert all(settings.get(key) == value for key, value in values.items())
                log = (root / ".nexora-update" / "updater.log").read_text(encoding="utf-8")
                assert all(stage in log for stage in ("checking", "waiting", "backup", "installing", "validating"))
                report = {"stable": stable["html_url"], "preview": preview["html_url"], "updated_pid": pid,
                          "status": status["current_version"], "history": transaction, "data_and_settings": "verified"}
                (output / "result.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
                print(json.dumps(report, ensure_ascii=True), flush=True)
            finally:
                check(post_message(new_window, 0x0010, 0, 0))
    shutil.copy2(root / ".nexora-update" / "updater.log", output / "updater.log")


if __name__ == "__main__":
    main()
