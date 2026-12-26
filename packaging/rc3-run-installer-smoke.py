"""RC3 unsigned QA adapter, copied from the exact reviewed successful RC2 modernization. Only branch guard and frozen previous-RC2 argument adapted."""
import contextlib
import functools
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import types

SMOKE_PIN = "59a8a498212666fd47fe502e96aee2c4e9b40622192bb1d6849cb1d0d62756c5"
DESKTOP_PIN = "bea12a32dab24da89102433e6de6d8d17de60599d49331dd69f31624678f73d9"


def require(value, detail):
    if not value:
        raise RuntimeError(detail)


def hosted_only():
    expected = {
        "GITHUB_REPOSITORY": "Sh1kami/NEXORA", "GITHUB_REF": "refs/heads/preview/rc3-public-safe-unsigned-qa-v3",
        "GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "github-hosted",
        "GITHUB_WORKFLOW_REF": "Sh1kami/NEXORA/.github/workflows/rc3-public-safe-unsigned-qa.yml@refs/heads/preview/rc3-public-safe-unsigned-qa-v3",
    }
    require(__debug__ and os.name == "nt" and all(os.environ.get(k) == v for k, v in expected.items()),
            "Disposable hosted Windows exact RC3 QA branch only")
    require(not any(os.environ.get(k) for k in (
        "NEXORA_UPDATE_SIGNING_KEY", "NEXORA_GOOGLE_DESKTOP_SECRET",
        "NEXORA_GOOGLE_CLIENT_ID", "GH_TOKEN", "GITHUB_TOKEN")),
        "Credentials forbidden during installer QA")


# Exact RC2 source fixture modernization, not an application source patch.
# The pinned legacy harness assumed that *.sqlite3 identified a single database.
# Current data_path() is ledger.sqlite3, and legal::connect creates another DB.
# The actual native widget layout uses background/outline/blur, not framed.
# The existing stable native suite uses Phoenix and local-only settings.
FIXTURE_PREFS = {
    "ui_locale": "ru", "active_server": "Phoenix", "profile_nickname": "Installer QA",
    "cloud_disabled": "1", "cloud_prompt_dismissed": "1",
    "updates_start": "0", "updates_background": "0", "close_to_tray": "0",
    "game_hotkey": "", "game_processes": "nexora-qa-never-game.exe", "ui_fx_enabled": "0",
}



def materialize_pinned_harness(candidate):
    # Windows Git may check an LF blob out as CRLF. Validate the actual
    # committed bytes AND every working byte before restoring canonical LF.
    # Never silently repair a modified harness or relax either SHA256 pin.
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=candidate).decode("ascii").strip()
    require(head == os.environ.get("GITHUB_SHA"), "Candidate HEAD changed before installer QA")
    inspected = []
    for filename, digest in (("smoke_windows.py", SMOKE_PIN), ("vexora_native_smoke.py", DESKTOP_PIN)):
        path = candidate / "packaging" / filename
        require(path.is_file() and not path.is_symlink() and path.resolve().is_relative_to(candidate),
                "Pinned candidate installer harness path invalid: " + filename)
        canonical = subprocess.check_output(["git", "cat-file", "blob", head + ":packaging/" + filename], cwd=candidate)
        require(hashlib.sha256(canonical).hexdigest() == digest and b"\r" not in canonical,
                "Pinned candidate installer Git blob changed: " + filename)
        actual = path.read_bytes()
        require(actual == canonical or actual == canonical.replace(b"\n", b"\r\n"),
                "Pinned candidate installer harness changed: " + filename)
        inspected.append((path, digest, canonical, actual))
    # Validate both first. Only the disposable hosted checkout is materialized.
    for path, digest, canonical, actual in inspected:
        if actual != canonical:
            path.write_bytes(canonical)
        require(hashlib.sha256(path.read_bytes()).hexdigest() == digest,
                "Pinned candidate installer harness materialization failed: " + path.name)


def modernize_fixture_source(raw):
    require(hashlib.sha256(raw).hexdigest() == SMOKE_PIN, "Legacy smoke source SHA differs")
    source = raw.decode("utf-8")
    changes = (
        (
            '        database, = (temp / "nexora-data").rglob("*.sqlite3")',
            '        desktop.phase = "seed-current-portable-ledger"\n'
            '        database = temp / "nexora-data" / "ledger.sqlite3"\n'
            '        assert database.is_file() and not database.is_symlink()\n'
            '        assert database.resolve() == temp.resolve() / "nexora-data" / "ledger.sqlite3"\n'
            '        legal = database.with_name("legal-library.sqlite3")\n'
            '        if legal.exists():\n'
            '            assert legal.is_file() and not legal.is_symlink()\n'
            '            with closing(sqlite3.connect(legal.as_uri()+"?mode=ro", uri=True)) as library:\n'
            '                assert library.execute("PRAGMA integrity_check").fetchone() == ("ok",)\n'
            '                assert library.execute(\"SELECT 1 FROM sqlite_master WHERE type=\'table\' AND name=\'documents\'\").fetchone() == (1,)'
        ),
        (
            '        with closing(sqlite3.connect(database)) as db, db:\n'
            '            assert db.execute("PRAGMA integrity_check").fetchone()[0] == "ok"\n'
            '            schema = db.execute("PRAGMA user_version").fetchone()[0]\n'
            '            db.execute("INSERT INTO local_settings(key,value) VALUES(\'active_server\',\'QA\')")\n'
            '            config = dict(enabled=True, pinned=True, passthrough=False, framed=True,\n'
            '                          opacity=245, zoom=1.0, size=[400, 220], position=None)',
            '        with closing(sqlite3.connect(database.as_uri()+"?mode=rw", uri=True)) as db, db:\n'
            '            assert db.execute("PRAGMA integrity_check").fetchone()[0] == "ok"\n'
            '            schema = db.execute("PRAGMA user_version").fetchone()[0]\n'
            '            assert schema == 21, "Current reviewed ledger schema differs"\n'
            '            assert {row[0] for row in db.execute("SELECT name FROM sqlite_master WHERE type=\'table\'")} >= {"accounts","entries","local_settings","cloud_identity"}\n'
            '            assert db.execute("SELECT COUNT(*) FROM cloud_identity").fetchone() == (0,)\n'
            '            db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", FIXTURE_PREFS.items())\n'
            '            config = dict(enabled=True, pinned=True, passthrough=False, background=True, outline=True, blur=None,\n'
            '                          opacity=245, zoom=1.0, size=[340, 230], position=None)'
        ),
        (
            '        widgets = run_app(desktop, exe, ("NEXORA · Баланс", "NEXORA · Цели"),',
            '        desktop.phase = "native-widget-and-game-fixture"\n'
            '        widgets = run_app(desktop, exe, ("NEXORA · Баланс", "NEXORA · Цели"),'
        ),
        (
            '        db.execute("INSERT INTO accounts(id,server,name,available,balance) VALUES(?, \'QA\', \'Bank\', 1, 500)",\n'
            '                   (account,))\n'
            '        db.execute("INSERT INTO entries(id,server,kind,amount,credit,date,category,comment) "\n'
            '                   "VALUES(?, \'QA\', 1, 500, ?, 0, \'\', \'\')", (str(uuid.uuid4()), account))',
            '        db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", FIXTURE_PREFS.items())\n'
            '        db.execute("INSERT INTO accounts(id,server,name,available,balance) VALUES(?, \'Phoenix\', \'Bank\', 1, 500)",\n'
            '                   (account,))\n'
            '        db.execute("INSERT INTO entries(id,server,kind,amount,credit,date,category,comment) "\n'
            '                   "VALUES(?, \'Phoenix\', 1, 500, ?, 0, \'\', \'\')", (str(uuid.uuid4()), account))'
        ),
    )
    # The former RC2 controller only ran fresh installer QA. With --previous,
    # the legacy upgrade seed also needs a real supported game-server name
    # and offline settings, never the fictitious "QA upgrade" server.
    old_upgrade = """        db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", [
            ("active_server", "QA upgrade"), ("profile_nickname", "Upgrade profile"),
            ("ui_advanced", "1"), ("game_hotkey", ""),
        ])
        db.execute("INSERT INTO accounts(id,server,name,available,balance) VALUES(?, ?, ?, 1, 500)",
                   (account, "QA upgrade", "Bank"))
        db.execute("INSERT INTO entries(id,server,kind,amount,credit,date,category,comment) "
                   "VALUES(?, ?, 1, 500, ?, 0, '', '')", (str(uuid.uuid4()), "QA upgrade", account))"""
    new_upgrade = """        db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)",
                       {**FIXTURE_PREFS, "profile_nickname":"Upgrade profile", "ui_advanced":"1"}.items())
        db.execute("INSERT INTO accounts(id,server,name,available,balance) VALUES(?, ?, ?, 1, 500)",
                   (account, "Phoenix", "Bank"))
        db.execute("INSERT INTO entries(id,server,kind,amount,credit,date,category,comment) "
                   "VALUES(?, ?, 1, 500, ?, 0, '', '')", (str(uuid.uuid4()), "Phoenix", account))"""
    changes += ((old_upgrade, new_upgrade),)
    for old, new in changes:
        require(source.count(old) == 1, "Exact reviewed smoke fixture hunk missing or ambiguous")
        source = source.replace(old, new, 1)
    return source


def load_modernized_smoke(path):
    # Keep module name and __file__ pointing at the genuine candidate source
    # so its migration scripts and the adapter use their original resolution.
    require("smoke_windows" not in sys.modules, "Unexpected preloaded smoke module")
    module = types.ModuleType("smoke_windows")
    module.__file__ = str(path)
    module.__package__ = ""
    module.FIXTURE_PREFS = FIXTURE_PREFS.copy()
    source = modernize_fixture_source(path.read_bytes())
    sys.modules[module.__name__] = module
    try:
        exec(compile(source, str(path), "exec"), module.__dict__)
    except BaseException:
        sys.modules.pop(module.__name__, None)
        raise
    return module


def run_original(smoke, adapter, work, dist, diagnostics, previous):
    # Only replace the desktop constructor, never the assertions in the old main.
    result = {}
    original_desktop = smoke.Desktop
    desktop = adapter.diagnostic_desktop(smoke, work, result, diagnostics, private=False)

    @contextlib.contextmanager
    def desktop_factory():
        with desktop as opened:
            require(opened is desktop and result.get("desktopMode") == "hosted-interactive-default"
                    and result.get("explorerTrayPresent") is True, "Actual Explorer tray desktop required")
            yield opened

    original_functions = {}
    phases = ("run_app", "verify_game_mode", "verify_installer",
              "verify_portable_upgrade", "verify_corrupt_startup", "verify_migration")
    for name in phases:
        original = getattr(smoke, name)
        original_functions[name] = original

        def scoped(function, phase):
            @functools.wraps(function)
            def invoke(*args, **kwargs):
                prior = desktop.phase
                desktop.phase = phase
                value = function(*args, **kwargs)
                desktop.phase = prior
                return value
            return invoke
        setattr(smoke, name, scoped(original, name))

    before = sys.argv
    captured = io.StringIO()
    try:
        smoke.Desktop = desktop_factory
        sys.argv = [str(smoke.__file__), "--dist", str(dist), "--previous", str(previous)]
        with contextlib.redirect_stdout(captured):
            smoke.main()
        proof = json.loads(captured.getvalue())
        require(all(proof.get(key) == "passed" for key in (
            "isolated_install_uninstall", "corrupt_database_unmodified_on_startup",
            "legacy_migration_and_backup", "tray_game_start_exit", "portable_upgrade", "installed_upgrade")),
            "Original installer smoke results incomplete")
        require(all(isinstance(proof.get(key), dict) for key in (
            "single_window", "tray_background", "with_widgets", "repeat_with_widgets")),
            "Original native window/game measurements incomplete")
        proof["desktopMode"] = result["desktopMode"]
        proof["explorerTrayPresent"] = result["explorerTrayPresent"]
        return proof
    except Exception:
        # The original diagnostic adapter emits only bounded redacted child output
        # on failure; route that to stderr, never mix it into success JSON.
        for line in captured.getvalue().splitlines():
            if line.startswith("native | "):
                print(line, file=sys.stderr, flush=True)
        raise
    finally:
        sys.argv = before
        smoke.Desktop = original_desktop
        for name, function in original_functions.items():
            setattr(smoke, name, function)


def main():
    hosted_only()
    require(len(sys.argv) == 6, "Candidate checkout, dist, frozen signed RC2, proof and diagnostics paths required")
    candidate, dist = [Path(v).resolve(strict=True) for v in sys.argv[1:3]]
    previous=Path(sys.argv[3]).resolve(strict=True)
    expected_prior=(Path(os.environ["RUNNER_TEMP"])/"nexora-rc3-exact-prior"/"signed").resolve(strict=True)
    require(previous==expected_prior, "Only frozen signed RC2 prior is allowed")
    for filename,digest in (("Nexora.exe","9a4190e98e68824d3726f8ad58eec27d981467ae8ea74799b48143b3d0b01744"),("Nexora-Setup.exe","14d4248d2d48e22398712c7abfdf5c3e048bcdbb3ede9e8e3a310de633edb4c5")):
        path=previous/filename
        require(path.is_file() and not path.is_symlink() and hashlib.sha256(path.read_bytes()).hexdigest()==digest,"Wrong frozen prior binary: "+filename)
    proof, diagnostics = [Path(v).resolve() for v in sys.argv[4:6]]
    require(proof != diagnostics and not proof.exists() and not diagnostics.exists(),
            "Fresh distinct evidence destinations required")
    materialize_pinned_harness(candidate)
    sys.path.insert(0, str(candidate / "packaging"))
    smoke = load_modernized_smoke(candidate / "packaging/smoke_windows.py")
    import vexora_native_smoke as adapter
    require(Path(smoke.__file__).resolve() == candidate / "packaging/smoke_windows.py"
            and Path(adapter.__file__).resolve() == candidate / "packaging/vexora_native_smoke.py",
            "Unexpected installer harness imports")
    runner_temp = Path(os.environ["RUNNER_TEMP"]).resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="rc2-installer-qa-", dir=runner_temp, ignore_cleanup_errors=True) as folder:
        work = Path(folder)
        local, roaming, profile, temp = [work / name for name in ("local", "roaming", "profile", "temp")]
        for path in (local, roaming, profile, temp):
            path.mkdir()
        changes = {
            "LOCALAPPDATA": str(local), "APPDATA": str(roaming), "USERPROFILE": str(profile),
            "HOME": str(profile), "TEMP": str(temp), "TMP": str(temp),
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": "", "WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER": "",
            "WEBVIEW2_WAIT_FOR_SCRIPT_DEBUGGER": "", "WEBVIEW2_USER_DATA_FOLDER": None,
            "HTTP_PROXY": "http://127.0.0.1:1", "HTTPS_PROXY": "http://127.0.0.1:1",
            "ALL_PROXY": "http://127.0.0.1:1", "NO_PROXY": "localhost,127.0.0.1",
        }
        saved = {key: os.environ.get(key) for key in changes}
        prior_tempdir = tempfile.tempdir
        try:
            for key, value in changes.items():
                if value is None:
                    os.environ.pop(key, None)
                else:
                    os.environ[key] = value
            tempfile.tempdir = str(temp)
            result = run_original(smoke, adapter, work, dist, diagnostics, previous)
            proof.write_text(json.dumps(result, ensure_ascii=True, indent=2) + "\n", encoding="utf-8")
        finally:
            tempfile.tempdir = prior_tempdir
            for key, value in saved.items():
                if value is None:
                    os.environ.pop(key, None)
                else:
                    os.environ[key] = value


if __name__ == "__main__":
    main()
