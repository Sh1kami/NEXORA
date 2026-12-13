"""Exercise a locally signed update against a disposable copy of NEXORA 0.4.0."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from smoke_windows import Desktop, run_app, seed_upgrade_state, sha256, verify_upgrade_state


def run(executable, *args):
    environment = {**os.environ, "WEBVIEW2_USER_DATA_FOLDER": str(executable.parent / ".qa-updater-webview")}
    result = subprocess.run([executable, *args], text=True, encoding="utf-8",
                            capture_output=True, timeout=90, creationflags=subprocess.CREATE_NO_WINDOW,
                            env=environment)
    return json.loads(result.stdout.strip().splitlines()[-1])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("previous", type=Path)
    parser.add_argument("package", type=Path)
    parser.add_argument("broken_package", type=Path)
    args = parser.parse_args()
    with Desktop() as desktop, tempfile.TemporaryDirectory(prefix="nexora-signed-qa-") as folder:
        root = Path(folder)
        app = Path(shutil.copy2(args.previous / "Nexora.exe", root))
        recovery = Path(shutil.copy2(args.package / "update.exe", root / "update-recovery.exe"))
        old_app_hash = sha256(app)
        run_app(desktop, app, measure=False)
        database = root / "nexora-data" / "ledger.sqlite3"
        baseline = seed_upgrade_state(database)
        original = sha256(database)
        def apply(package, *flags):
            return run(recovery, "--apply", "--package", str(package.resolve()), "--no-restart", *flags)

        tampered = root / "tampered"
        shutil.copytree(args.package, tampered)
        with (tampered / "update-manifest.json").open("ab") as file:
            file.write(b" ")
        result = apply(tampered)
        assert result["status"] == "invalid_signature", result
        assert sha256(app) == old_app_hash and sha256(database) == original

        result = apply(args.broken_package)
        assert result["status"] == "rolled_back", result
        assert sha256(app) == old_app_hash and sha256(database) == original
        assert not (root / "update.exe").exists()

        result = apply(args.package)
        assert result["status"] == "success", result
        assert sha256(app) == sha256(args.package / "Nexora.exe")
        assert sha256(root / "update.exe") == sha256(args.package / "update.exe")
        assert sha256(database) == original
        run_app(desktop, app, measure=False)
        verify_upgrade_state(database, baseline)
        verify_upgrade_state(root / ".nexora-update" / "ledger-before-update.sqlite3", baseline)

        updater = root / "update.exe"
        updater.unlink()
        result = apply(args.package, "--repair")
        assert result["status"] == "success", result
        assert sha256(updater) == sha256(args.package / "update.exe")
        result = run(updater, "--history")
        assert [entry["result"] for entry in result["history"][:3]] == ["repaired", "updated", "rollback"], result
        recovery.unlink()
        run(updater, "--status")
        assert sha256(recovery) == sha256(updater)

        control = root / ".nexora-update"
        shutil.copy2(app, control / "Nexora.exe.backup")
        original_exe = sha256(app)
        shutil.copy2(updater, app)
        (control / "transaction.json").write_text(json.dumps({
            "old_app": True, "old_updater": True, "change_app": True, "change_updater": False,
        }), encoding="utf-8")
        assert run(recovery, "--recover")["status"] == "rolled_back"
        assert sha256(app) == original_exe and sha256(database) == original
        assert run(recovery, "--recover")["status"] == "up_to_date"
        print(json.dumps({"tampered_manifest": "rejected", "broken_exe": "rolled_back",
                          "signed_upgrade_040_to_050": "passed", "sqlite_unchanged": True,
                          "repair": "passed", "history": "passed", "recovery_replaced": True,
                          "interrupted_install_recovered": True}))


if __name__ == "__main__":
    main()
