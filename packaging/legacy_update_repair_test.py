"""Exercise public legacy binaries and their signed offline update bridge."""
import argparse
import base64
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import uuid
from live_update_windows import check_cdp, node_ui, wait_until, windows
from smoke_windows import Desktop, check, post_message, seed_upgrade_state, verify_upgrade_state


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def call(exe, env, *args, success=True):
    result = subprocess.run([exe, *args], env=env, encoding="utf-8", capture_output=True,
                            creationflags=subprocess.CREATE_NO_WINDOW, timeout=120)
    lines = [json.loads(line) for line in result.stdout.splitlines() if line.startswith("{")]
    assert bool(result.returncode == 0) == success and lines, result.stdout + result.stderr
    return lines[-1], lines


def save_photo(target):
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(bytes.fromhex("89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c489"
                                    "0000000d49444154789c63606060f80f0001040100a9e115ec0000000049454e44ae426082"))


def run_case(desktop, package, previous, work, evidence, installed, candidate=False):
    root = work / "App"
    root.mkdir()
    for name in ("Nexora.exe", "update.exe", "update-recovery.exe"):
        shutil.copyfile(previous / name, root / name)
    local = work / "AppData"
    local.mkdir()
    if installed:
        (root / "nexora-installed").write_text("sandbox", encoding="utf-8")
    home = local / "Nexora" if installed else root / "nexora-data"
    db_file = home / "ledger.sqlite3"
    env = dict(os.environ, LOCALAPPDATA=str(local), WEBVIEW2_USER_DATA_FOLDER=str(work / "fixture-1"))
    app = root / "Nexora.exe"
    updater = root / "update.exe"
    recovery = root / "update-recovery.exe"
    old_versions = json.loads((previous / "update-manifest.json").read_text(encoding="utf-8"))
    old_version = old_versions["version"]
    target = json.loads((package / "update-manifest.json").read_text(encoding="utf-8"))
    target_version = target["version"]
    startup_state, _ = call(updater, env, "--check")
    assert startup_state["current_version"] == old_version, startup_state
    if candidate:
        assert startup_state["status"] == "up_to_date", startup_state
    else:
        assert startup_state["status"] == "error" and "HTTP 301" in startup_state["message"], startup_state
    with desktop.start(app, environment=env) as initial:
        wait_until(lambda: db_file.is_file() and initial.windows().get("NEXORA"), 24, "Original did not start")
        hwnd = initial.windows()["NEXORA"]
        with closing(sqlite3.connect(db_file)) as db, db:
            db.execute("INSERT OR REPLACE INTO local_settings(key,value) VALUES('close_to_tray','0')")
        check(post_message(hwnd, 0x0010, 0, 0))
        initial.wait(8000)
    baseline = seed_upgrade_state(db_file)
    photo = home / "photos" / "qa" / "fixture.png"
    save_photo(photo)
    owner = str(uuid.uuid4())
    protected = subprocess.check_output(
        ["pwsh", "-NoProfile", "-NonInteractive", "-Command",
         "[Convert]::ToBase64String([Security.Cryptography.ProtectedData]::Protect("
         "[Text.Encoding]::UTF8.GetBytes(('a' * 64)),$null,[Security.Cryptography.DataProtectionScope]::CurrentUser))"],
        text=True, timeout=12, creationflags=subprocess.CREATE_NO_WINDOW).strip()
    blob = base64.b64decode(protected, validate=True)
    google_session = base64.b64encode(blob).decode("ascii")
    with closing(sqlite3.connect(db_file)) as db, db:
        db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", [
            ("updates_start", "1"), ("updates_background", "1"), ("cloud_disabled", "1"),
            ("close_to_tray", "0"), ("game_processes", "nexora-qa-none.exe"),
            ("google_drive_refresh", google_session)])
        db.execute("INSERT INTO cloud_identity(singleton,endpoint,nickname,server,secret,owner) VALUES(1,?,?,?,?,?)",
                   ("https://script.google.com/macros/s/fake/exec", "Upgrade profile", "QA upgrade", blob, owner))
    with socket.socket() as listener:
        listener.bind(("127.0.0.1",0))
        port = listener.getsockname()[1]
    env.update(WEBVIEW2_USER_DATA_FOLDER=str(work / "fixture-2"),
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={port}")
    check_path = root / ".nexora-update" / "last-check.json"
    check_path.unlink()
    with desktop.start(app, environment=env) as process:
        hw = wait_until(lambda: process.windows().get("NEXORA"), 24, "Legacy main window")
        wait_until(check_path.exists, 30, "Automatic updater did not write a result")
        automatic = json.loads(check_path.read_text(encoding="utf-8"))
        if candidate:
            assert automatic["status"] == "up_to_date", automatic
        else:
            assert automatic["status"] == "error" and "HTTP 301" in automatic["message"], automatic
        wait_until(lambda: check_cdp(port), 25, "Main WebView2")
        node_ui(port, "stable-current" if candidate else "legacy-301", version=old_version, output=str(evidence))
        check(post_message(hw, 0x0010, 0, 0))
        process.wait(8000)
    if candidate:
        with closing(sqlite3.connect(db_file)) as db:
            image_id, = db.execute("SELECT media_id FROM local_images WHERE entity='goal'").fetchone()
        photo = home / "images" / f"{image_id}.png"
    original_db, original_photo = digest(db_file), digest(photo)
    original_app, original_engine = digest(app), digest(updater)
    assert call(recovery, env, "--verify-package", "--package", str(package))[0]["version"] == target_version
    if candidate and not installed:
        blocked_webview = work / "blocked-webview"
        blocked_webview.write_text("QA: use a file where WebView2 needs its data directory",encoding="utf-8")
        rollback_env = dict(env, WEBVIEW2_USER_DATA_FOLDER=str(blocked_webview))
        rollback, _ = call(recovery,rollback_env,"--apply","--package",str(package),"--no-restart",success=False)
        assert rollback["status"] == "rolled_back", rollback
        assert digest(app) == original_app and digest(updater) == original_engine
        assert digest(db_file) == original_db and digest(photo) == original_photo
    if installed and not candidate:
        script = Path(__file__).with_name("Update-Repair.ps1")
        result, _ = call("pwsh", env, "-NoProfile", "-NonInteractive", "-File", str(script),
                         "-AppDirectory",str(root),"-PackageDirectory",str(package),"-NoRestart")
        assert result["status"] == "success", result
    else:
        result, stages = call(recovery, env, "--apply", "--package", str(package), "--no-restart")
        assert result["status"] == "success", result
        assert "validating" in {step.get("stage") for step in stages}
    for item in target["files"]:
        assert digest(root / item["path"]) == item["sha256"]
    assert digest(db_file) == original_db and digest(photo) == original_photo
    verify_upgrade_state(db_file, baseline)
    with closing(sqlite3.connect(db_file)) as db:
        assert db.execute("SELECT owner,secret FROM cloud_identity").fetchone() == (owner,blob)
        assert db.execute("SELECT value FROM local_settings WHERE key='google_drive_refresh'").fetchone() == (google_session,)
    current, _ = call(updater, env, "--check")
    assert current["status"] == "up_to_date" and current["current_version"] == target_version, current
    assert digest(recovery) == digest(updater), "Recovery was not refreshed from the trusted update"
    history, _ = call(updater, env, "--history")
    assert history["history"][0]["from"] == old_version and history["history"][0]["to"] == target_version
    assert original_app != digest(app) and original_engine != digest(updater)
    assert digest(db_file) == original_db
    if candidate:
        with desktop.start(app, environment=env) as process:
            hwnd = wait_until(lambda: process.windows().get("NEXORA"), 24, "Candidate main window")
            wait_until(lambda: check_cdp(port), 25, "Candidate WebView2")
            node_ui(port, "candidate-success", version=target_version, output=str(evidence))
            check(post_message(hwnd, 0x0010, 0, 0))
            process.wait(8000)
        verify_upgrade_state(db_file,baseline)
    elif installed:
        with updater.open("ab") as executable:
            executable.write(b"NEXORA QA CHECKSUM MARKER")
        assert digest(updater) != digest(package/"update.exe")
        with desktop.start(app, environment=env) as process:
            wait_until(lambda: process.windows().get("NEXORA"), 24, "Repaired 0.5.3 main window")
            wait_until(lambda: check_cdp(port), 25, "Repaired Main WebView2")
            node_ui(port, "repair-files", version="0.5.3", output=str(evidence))
            wait_until(lambda: any(title=="NEXORA Updater" for title,_,_ in windows(desktop)),20,"The independent repair UI did not start")
            process.wait(100000)
            new_window = wait_until(lambda: next((hwnd for title,hwnd,pid in windows(desktop)
                                                 if title=="NEXORA" and pid!=process.pid),None),
                                    65,"Repair did not restart NEXORA")
            try:
                assert digest(updater) == digest(package/"update.exe")
                assert digest(app) == digest(package/"Nexora.exe")
                history, _ = call(updater, env, "--history")
                assert history["history"][0]["result"]=="repaired"
            finally:
                check(post_message(new_window,0x0010,0,0))
        assert digest(photo)==original_photo
        verify_upgrade_state(db_file,baseline)
    return {"from":old_version, "to":target_version, "installed_layout":installed,
            "manual_and_start_301":not candidate,"original_recovery_applied":True,"unchanged_sqlite_photo_and_dpapi":True,
            "candidate_rollback_tested":candidate and not installed,
            "repair_button_tested":installed and not candidate,"check_after_repair":current["status"]}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("assets", type=Path)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--candidate", type=Path, help="Unpublished candidate, applied offline with the published 0.5.3 engine")
    parser.add_argument("--layout", choices=["portable","installed","both"], default="both")
    args = parser.parse_args()
    assets, evidence = args.assets.resolve(), args.evidence.resolve()
    evidence.mkdir(parents=True, exist_ok=True)
    reports = []
    with Desktop() as desktop, tempfile.TemporaryDirectory(prefix="nexora-signed-repair-",ignore_cleanup_errors=True) as temp:
        cases = (("0.5.3",False),("0.5.3",True)) if args.candidate else (("0.5.0",False),("0.5.0",True),("0.5.1-rc.1",False))
        for version, installed in cases:
            if args.layout != "both" and installed != (args.layout == "installed"):
                continue
            run_dir = Path(temp) / f"{version}-{installed}"
            run_dir.mkdir()
            screenshots = evidence / run_dir.name
            screenshots.mkdir(exist_ok=True)
            package = args.candidate.resolve() if args.candidate else assets / "0.5.3"
            report = run_case(desktop, package, assets / version, run_dir, screenshots, installed, candidate=bool(args.candidate))
            reports.append(report)
            print(json.dumps(report), flush=True)
    (evidence / "results.json").write_text(json.dumps(reports,indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
