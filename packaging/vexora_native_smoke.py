"""Exercise real packaged NEXORA/VEXORA in isolated Windows hosted-runner fixtures.

Requires Windows, Node/playwright-core (npm --prefix ui ci), WebView2 and either
a SHA-pinned embedded-capable VEXORA build or --unbundled for missing-artifact QA.
No user profile, game, real market operations, or external API credentials.
"""
from __future__ import annotations

import argparse
from contextlib import closing
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import time
import urllib.request

ROOT = Path(__file__).resolve().parent.parent


def wait_for(predicate, timeout, message):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(0.15)
    raise AssertionError(message)


def free_port() -> int:
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def closed_listener(url: str) -> bool:
    # URL is first validated by Node. Never connect to arbitrary network host.
    import urllib.parse
    target = urllib.parse.urlsplit(url)
    assert target.scheme == "http" and target.hostname == "127.0.0.1" and target.port
    try:
        with socket.create_connection(("127.0.0.1", target.port), timeout=0.5):
            return False
    except OSError:
        return True


def inspect_sidecar_windows(smoke, desktop, temporary_root):
    """Inspect only visible windows on our private desktop."""
    query_image = smoke.bind(smoke.kernel, "QueryFullProcessImageNameW", smoke.w.BOOL,
                             smoke.w.HANDLE, smoke.w.DWORD, smoke.w.LPWSTR, smoke.c.POINTER(smoke.w.DWORD))
    open_process = smoke.bind(smoke.kernel, "OpenProcess", smoke.w.HANDLE, smoke.w.DWORD,
                              smoke.w.BOOL, smoke.w.DWORD)
    observed = []

    @smoke.enum_callback
    def collect(hwnd, _):
        if not smoke.window_visible(hwnd):
            return True
        pid = smoke.w.DWORD()
        smoke.pid_for_window(hwnd, smoke.c.byref(pid))
        title = smoke.c.create_unicode_buffer(256)
        smoke.window_title(hwnd, title, len(title))
        image = smoke.c.create_unicode_buffer(32768)
        length = smoke.w.DWORD(len(image))
        handle = open_process(0x1000, False, pid.value)
        path = None
        if handle:
            try:
                if query_image(handle, 0, image, smoke.c.byref(length)):
                    path = Path(image.value)
            finally:
                smoke.close_handle(handle)
        if title.value.upper().startswith("VEXORA") or (
            path and path.name.lower() == "vexora-0.1.0-portable.exe"
            and temporary_root in path.parents
        ):
            observed.append(pid.value)
        return True

    if not smoke.enumerate_windows(desktop.handle, collect, 0):
        raise RuntimeError("Private desktop inspection failed")
    return observed


def assert_ready_process_exits(smoke, probe):
    open_process = smoke.bind(smoke.kernel, "OpenProcess", smoke.w.HANDLE, smoke.w.DWORD,
                             smoke.w.BOOL, smoke.w.DWORD)
    handle = open_process(0x00100000, False, probe["pid"])  # SYNCHRONIZE
    if handle:
        try:
            assert smoke.wait_process(handle, 15_000) == 0, "Embedded VEXORA PID did not exit with NEXORA"
        finally:
            smoke.close_handle(handle)
    wait_for(lambda: closed_listener(probe["url"]), 10, "Embedded HTTP listener survived NEXORA exit")


def sidecar_processes(temporary_root):
    # Filter by the specific artifact name and our private fixture directory;
    # never enumerate or terminate unrelated installed VEXORA processes.
    script = """
    $prefix = $env:VEXORA_QA_SESSION_ROOT
    Get-CimInstance Win32_Process -Filter "Name='VEXORA-0.1.0-Portable.exe'" |
      Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith($prefix,
                    [StringComparison]::OrdinalIgnoreCase) } |
      ForEach-Object { $_.ProcessId }
    """
    result = subprocess.run(
        ["pwsh", "-NoProfile", "-NonInteractive", "-Command", script],
        check=True, capture_output=True, text=True, timeout=15,
        env={**os.environ, "VEXORA_QA_SESSION_ROOT": str(temporary_root) + os.sep},
        creationflags=subprocess.CREATE_NO_WINDOW,
    )
    return [int(line) for line in result.stdout.splitlines() if line.strip().isdigit()]


def main():
    if os.name != "nt" or os.environ.get("GITHUB_ACTIONS") != "true":
        raise RuntimeError("Run native VEXORA smoke only on a disposable hosted Windows runner")
    import smoke_windows as smoke

    parser = argparse.ArgumentParser()
    parser.add_argument("nexora_exe", type=Path)
    parser.add_argument("report", type=Path)
    parser.add_argument("--unbundled", action="store_true")
    args = parser.parse_args()
    candidate = args.nexora_exe.resolve(strict=True)
    report_path = args.report.resolve()
    report_path.parent.mkdir(parents=True, exist_ok=True)
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    result = {"bundled": not args.unbundled, "checks": {}}

    with smoke.Desktop() as desktop, tempfile.TemporaryDirectory(
        prefix="nexora-vexora-qa-", dir=target, ignore_cleanup_errors=True
    ) as folder:
        work = Path(folder)
        app = work / "Nexora.exe"
        shutil.copy2(candidate, app)
        local = work / "local"
        temp = work / "temp"
        roaming = work / "roaming"
        for path in (local, temp, roaming):
            path.mkdir()
        environment = {
            "LOCALAPPDATA": str(local), "APPDATA": str(roaming),
            "TEMP": str(temp), "TMP": str(temp),
            "WEBVIEW2_USER_DATA_FOLDER": str(work / "webview"),
            "HTTP_PROXY": "http://127.0.0.1:1", "HTTPS_PROXY": "http://127.0.0.1:1",
            "ALL_PROXY": "http://127.0.0.1:1", "NO_PROXY": "localhost,127.0.0.1",
        }
        # First launch creates the real database schema. Seed only its private
        # copy, using NEXORA's existing test fixture and no cloud identity.
        smoke.run_app(desktop, app, environment=environment, measure=False)
        database = work / "nexora-data" / "ledger.sqlite3"
        account, schema = smoke.seed_upgrade_state(database)
        with closing(sqlite3.connect(database)) as connection, connection:
            connection.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", [
                ("ui_locale", "ru"), ("cloud_disabled", "1"), ("cloud_prompt_dismissed", "1"),
                ("updates_start", "0"), ("updates_background", "0"), ("close_to_tray", "0"),
                ("ui_advanced", "1"), ("game_hotkey", ""), ("game_processes", "nexora-qa-never-game.exe"),
            ])
        stages = ["unbundled"] if args.unbundled else ["lifecycle", "parent-loss"]
        for mode in stages:
            port = free_port()
            env = {**environment, "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": f"--remote-debugging-port={port}"}
            with desktop.start(app, environment=env) as process:
                def cdp_up():
                    try:
                        with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/version", timeout=1) as response:
                            return bool(json.load(response))
                    except OSError:
                        return False
                wait_for(cdp_up, 30, "WebView2 debugging port unavailable")
                stage_report = work / f"{mode}.json"
                with subprocess.Popen(
                    ["node", str(Path(__file__).with_suffix(".mjs")), str(port), mode, str(temp), str(stage_report)],
                    stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, encoding="utf-8",
                    creationflags=subprocess.CREATE_NO_WINDOW,
                ) as check:
                    deadline = time.monotonic() + 300
                    try:
                        while check.poll() is None and time.monotonic() < deadline:
                            assert not inspect_sidecar_windows(smoke, desktop, temp), "VEXORA opened a separate native window"
                            time.sleep(0.25)
                        if check.poll() is None:
                            raise TimeoutError("VEXORA native UI test timeout")
                        assert check.returncode == 0, check.stderr.read()
                    finally:
                        if check.poll() is None:
                            check.kill()
                            check.wait(5)
                stage_data = json.loads(stage_report.read_text(encoding="utf-8"))
                probe = stage_data.pop("parentExitProbe", None)
                result["checks"][mode] = stage_data
                assert not inspect_sidecar_windows(smoke, desktop, temp), "VEXORA opened a separate native window"
                hwnd = process.windows().get("NEXORA")
                assert hwnd, "NEXORA native window missing"
                if mode == "parent-loss":
                    # Only the process started above in a private test fixture.
                    # A force-close verifies JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE.
                    smoke.check(smoke.terminate(process.process, 1))
                    assert smoke.wait_process(process.process, 15_000) == 0
                else:
                    smoke.check(smoke.post_message(hwnd, 0x0010, 0, 0))  # WM_CLOSE
                    process.wait(20_000)
                if probe:
                    assert_ready_process_exits(smoke, probe)
                    wait_for(lambda: not sidecar_processes(temp), 20, "Sidecar wrapper or worker survived parent exit")
                    result["checks"][mode]["parentCleanup"] = True
                result["checks"][mode]["noSeparateNativeWindow"] = True
            # Preserve the QA financial values and prove VEXORA didn't create
            # NEXORA ledger operations or cloud profile records.
            with closing(sqlite3.connect(database)) as connection:
                assert connection.execute("PRAGMA integrity_check").fetchone() == ("ok",)
                assert connection.execute("PRAGMA user_version").fetchone()[0] == schema
                assert connection.execute("SELECT balance FROM accounts WHERE id=?", (account,)).fetchone() == (500,)
                assert connection.execute("SELECT COUNT(*) FROM entries").fetchone() == (1,)
                assert connection.execute("SELECT COUNT(*) FROM cloud_identity").fetchone() == (0,)
            result["checks"][mode]["ledgerPreserved"] = True
            # Incrementally preserve only boolean QA results (no tokens,
            # actual dynamic ports or process arguments).
            report_path.write_text(json.dumps(result, indent=2), encoding="utf-8")
    print("VEXORA native smoke passed: " + ", ".join(result["checks"]))


if __name__ == "__main__":
    main()
