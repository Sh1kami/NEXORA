"""RC5 local reset/relaunch smoke: packaged app, disposable hosted Windows only."""
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from urllib.parse import urlsplit

if (os.name != "nt" or os.environ.get("GITHUB_ACTIONS") != "true"
        or os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted"):
    raise RuntimeError("Native reset smoke is restricted to disposable hosted Windows runners")
if not __debug__:
    raise RuntimeError("Native reset checks must not run with Python assertions disabled")

import smoke_windows as smoke
from vexora_native_smoke import (
    ROOT, LOCAL_OPENER, cdp_registry, cdp_snapshot, diagnostic_desktop,
    free_port, fresh_webview_profile, powershell_pids, process_image,
    redact_diagnostics, wait_for,
)

def fixture_pids(exe):
    return powershell_pids("""
        Get-CimInstance Win32_Process -Filter "Name='Nexora.exe'" |
          Where-Object { $_.ExecutablePath -and $_.ExecutablePath.Equals(
              $env:NEXORA_RESET_QA_EXE, [StringComparison]::OrdinalIgnoreCase) } |
          ForEach-Object { $_.ProcessId }
    """, {"NEXORA_RESET_QA_EXE": str(exe.resolve())})

def fixture_windows(desktop, exe):
    open_process = smoke.bind(smoke.kernel, "OpenProcess", smoke.w.HANDLE,
                             smoke.w.DWORD, smoke.w.BOOL, smoke.w.DWORD)
    found = {}
    @smoke.enum_callback
    def collect(hwnd, _):
        if not smoke.window_visible(hwnd):
            return True
        title = smoke.c.create_unicode_buffer(256)
        smoke.window_title(hwnd, title, len(title))
        if title.value != "NEXORA":
            return True
        pid = smoke.w.DWORD()
        smoke.pid_for_window(hwnd, smoke.c.byref(pid))
        handle = open_process(0x00101000, False, pid.value)
        if handle:
            try:
                if process_image(smoke, handle) == exe.resolve():
                    found[pid.value] = hwnd
            finally:
                smoke.close_handle(handle)
        return True
    smoke.check(smoke.enumerate_windows(desktop.handle, collect, 0))
    return found

def cleanup_fixture(exe):
    open_process = smoke.bind(smoke.kernel, "OpenProcess", smoke.w.HANDLE,
                             smoke.w.DWORD, smoke.w.BOOL, smoke.w.DWORD)
    for pid in fixture_pids(exe):
        handle = open_process(0x00101001, False, pid)
        if handle:
            try:
                # Revalidate exact disposable path on the retained handle.
                if process_image(smoke, handle) == exe.resolve():
                    smoke.terminate(handle, 1)
                    smoke.wait_process(handle, 5000)
            finally:
                smoke.close_handle(handle)

def cdp_ready(port):
    try:
        with LOCAL_OPENER.open(f"http://127.0.0.1:{port}/json/version", timeout=1) as response:
            raw = response.read(65537)
            assert len(raw) <= 65536
            value = json.loads(raw)
    except (OSError, ValueError):
        return False
    ws = urlsplit(value.get("webSocketDebuggerUrl", ""))
    assert (ws.scheme == "ws" and ws.hostname in ("127.0.0.1", "localhost")
            and ws.port == port and ws.path.startswith("/devtools/browser/")
            and not ws.username and not ws.password and value.get("Browser"))
    return True

def run_ui(port, stage, work):
    proc = subprocess.run(["node", str(Path(__file__).with_suffix(".mjs")), str(port), stage],
        capture_output=True, timeout=75, creationflags=subprocess.CREATE_NO_WINDOW)
    assert proc.returncode == 0, redact_diagnostics(proc.stderr, work)


def fixture_owns_cdp(process, profile, port):
    details = cdp_snapshot(smoke, process, profile, port)
    assert details.get("fixtureOwnsListener") is True
    # Refuse an unexpectedly exposed debugger, even on a hosted runner.
    check = subprocess.run(["pwsh", "-NoProfile", "-NonInteractive", "-Command",
        "Get-NetTCPConnection -State Listen -LocalPort ([int]$env:NEXORA_RESET_QA_PORT) | ForEach-Object { $_.LocalAddress }"],
        capture_output=True, text=True, timeout=20, check=True,
        env={**os.environ, "NEXORA_RESET_QA_PORT":str(port)}, creationflags=subprocess.CREATE_NO_WINDOW)
    addresses = {line.strip() for line in check.stdout.splitlines() if line.strip()}
    assert addresses and addresses <= {"127.0.0.1", "::1"}, "Debugger must remain loopback-only"

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def main():
    assert len(sys.argv) == 3, "Usage: reset_native_smoke.py NEXORA_EXE REPORT"
    candidate = Path(sys.argv[1]).resolve(strict=True)
    report_path = Path(sys.argv[2]).resolve()
    assert candidate.name.lower() == "nexora.exe" and candidate.is_file()
    report_path.parent.mkdir(parents=True, exist_ok=True)
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    report = {"candidateSha256": sha(candidate), "checks": {}}
    checks = report["checks"]
    with tempfile.TemporaryDirectory(prefix="nexora-reset-qa-", dir=target, ignore_cleanup_errors=True) as folder:
        work = Path(folder)
        exe = Path(shutil.copy2(candidate, work / "Nexora.exe"))
        assert sha(exe) == report["candidateSha256"]
        # Portable copy only: no installed marker, no host/user data locations.
        local, roaming, temp = (work / x for x in ("local", "roaming", "temp"))
        for sub in (local, roaming, temp):
            sub.mkdir()
        env = {"LOCALAPPDATA":str(local), "APPDATA":str(roaming),
               "TEMP":str(temp), "TMP":str(temp),
               "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS":"",
               "WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER":"",
               "WEBVIEW2_WAIT_FOR_SCRIPT_DEBUGGER":"",
               "NEXORA_GOOGLE_CLIENT_ID":"", "NEXORA_GOOGLE_DESKTOP_SECRET":"",
               "HTTP_PROXY":"http://127.0.0.1:1", "HTTPS_PROXY":"http://127.0.0.1:1",
               "ALL_PROXY":"http://127.0.0.1:1", "NO_PROXY":"localhost,127.0.0.1"}
        with diagnostic_desktop(smoke, work, report, report_path, private=False) as desktop:
            try:
                desktop.phase = "initial-portable-schema"
                smoke.run_app(desktop, exe, environment={**env,
                    "WEBVIEW2_USER_DATA_FOLDER":str(fresh_webview_profile(work, "initial"))}, measure=False)
                data = work / "nexora-data"
                db = data / "ledger.sqlite3"
                marker = db.with_suffix(".reset-pending")
                account, schema = smoke.seed_upgrade_state(db)
                with closing(sqlite3.connect(db)) as conn, conn:
                    conn.execute("UPDATE accounts SET server='Phoenix' WHERE id=?", (account,))
                    conn.execute("UPDATE entries SET server='Phoenix' WHERE credit=?", (account,))
                    conn.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", [
                        ("active_server","Phoenix"), ("ui_locale","ru"), ("cloud_disabled","1"),
                        ("cloud_prompt_dismissed","1"), ("updates_start","0"), ("updates_background","0"),
                        ("close_to_tray","0"), ("ui_advanced","1"), ("game_hotkey",""),
                        ("game_processes","nexora-qa-never-game.exe"),
                    ])
                external = work / "manual-export.sqlite3"
                with closing(sqlite3.connect(db)) as src, closing(sqlite3.connect(external)) as dst:
                    src.backup(dst)
                preserved = {external: sha(external)}
                installed_sibling = local / "Nexora" / "ledger.sqlite3"
                installed_sibling.parent.mkdir()
                shutil.copy2(external, installed_sibling)
                preserved[installed_sibling] = sha(installed_sibling)
                for unrelated in (data / "unrelated.txt", roaming / "other-app.txt"):
                    unrelated.write_bytes(b"unrelated synthetic data")
                    preserved[unrelated] = sha(unrelated)
                purged = [data / "images" / "old-photo.qa", data / "backups" / "old-copy.sqlite3",
                          data / "recovery" / "old-recovery.qa"]
                for path in purged:
                    path.parent.mkdir(exist_ok=True)
                    if path.suffix == ".sqlite3":
                        shutil.copy2(external, path)
                    else:
                        path.write_bytes(b"synthetic local data explicitly included in reset")
                smoke.verify_upgrade_state(db, (account, schema))
                assert not marker.exists()
                desktop.phase = "confirmation-and-native-relaunch"
                port, profile = free_port(), fresh_webview_profile(work, "reset")
                debug_env = {**env,"WEBVIEW2_USER_DATA_FOLDER":str(profile),
                            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS":None}
                with cdp_registry(port), desktop.start(exe, environment=debug_env) as previous:
                    wait_for(lambda: cdp_ready(port), 60, "CDP unavailable before reset")
                    fixture_owns_cdp(previous, profile, port)
                    assert set(fixture_pids(exe)) == {previous.pid}
                    run_ui(port, "preflight", work)
                    assert smoke.wait_process(previous.process, 0) == 258 and not marker.exists()
                    smoke.verify_upgrade_state(db, (account, schema))
                    assert all(p.is_file() for p in purged)
                    assert all(p.is_file() and sha(p) == digest for p,digest in preserved.items())
                    checks["unconfirmedAndCancelledPreserved"] = True
                    run_ui(port, "confirm", work)
                    # Do not launch another copy here. The app is responsible for doing so.
                    previous.wait(20_000)
                    checks["priorProcessExitedCleanly"] = True
                    def replacement_visible():
                        windows = fixture_windows(desktop, exe)
                        return len(windows) == 1 and previous.pid not in windows
                    wait_for(replacement_visible, 90, "No automatic same-executable replacement window")
                    windows = fixture_windows(desktop, exe)
                    new_pid, hwnd = next(iter(windows.items()))
                    assert set(fixture_pids(exe)) == {new_pid}
                    checks["automaticDistinctReplacement"] = True
                    # Same fresh WebView profile/loopback port is inherited by the restart.
                    wait_for(lambda: cdp_ready(port), 60, "Replacement CDP endpoint unavailable")
                    # Confirm debugging endpoint still belongs only to this fixture.
                    open_process = smoke.bind(smoke.kernel, "OpenProcess", smoke.w.HANDLE,
                                              smoke.w.DWORD, smoke.w.BOOL, smoke.w.DWORD)
                    handle = open_process(0x00101000, False, new_pid)
                    smoke.check(handle)
                    try:
                        assert process_image(smoke, handle) == exe.resolve()
                        # Narrow adapter for existing CDP ownership helper.
                        class Replacement:
                            process = handle
                            def windows(self):
                                return {"NEXORA":hwnd}
                        # Browser process can briefly recycle its endpoint during host handoff;
                        # retry *read-only* fresh onboarding checks only, never the reset action.
                        for attempt in range(3):
                            try:
                                wait_for(lambda: cdp_ready(port), 30, "Replacement CDP endpoint unavailable")
                                fixture_owns_cdp(Replacement(), profile, port)
                                run_ui(port, "fresh", work)
                                break
                            except (AssertionError, subprocess.TimeoutExpired):
                                if attempt == 2 or smoke.wait_process(handle, 0) != 258:
                                    raise
                        checks["freshOnboardingRendered"] = True
                        assert not marker.exists() and db.is_file()
                        with closing(sqlite3.connect(db.resolve().as_uri()+"?mode=ro",uri=True)) as conn:
                            assert conn.execute("PRAGMA integrity_check").fetchone() == ("ok",)
                            assert conn.execute("SELECT COUNT(*) FROM accounts WHERE id=?", (account,)).fetchone() == (0,)
                            assert conn.execute("SELECT COUNT(*) FROM entries WHERE credit=?", (account,)).fetchone() == (0,)
                        assert all(not p.exists() for p in purged)
                        assert all(p.is_file() and sha(p) == digest for p,digest in preserved.items())
                        checks["onlyExplicitSyntheticLocalDataPurged"] = True
                        smoke.check(smoke.post_message(hwnd,0x0010,0,0))
                        assert smoke.wait_process(handle,10_000) == 0
                        exit_code = smoke.w.DWORD()
                        smoke.check(smoke.exit_code(handle,smoke.c.byref(exit_code)))
                        assert exit_code.value == 0
                        checks["replacementExitedCleanly"] = True
                    finally:
                        smoke.close_handle(handle)
                assert not fixture_pids(exe)
                checks["noFixtureProcessLeak"] = True
                assert sha(exe) == report["candidateSha256"], "Packaged test executable changed"
                report["passed"] = True
            finally:
                cleanup_fixture(exe)
    report_path.write_text(json.dumps(report,indent=2), encoding="utf-8")
if __name__ == "__main__":
    main()
