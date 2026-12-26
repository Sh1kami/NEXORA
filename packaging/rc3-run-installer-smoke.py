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
import time
import types

SMOKE_PIN = "59a8a498212666fd47fe502e96aee2c4e9b40622192bb1d6849cb1d0d62756c5"
DESKTOP_PIN = "bea12a32dab24da89102433e6de6d8d17de60599d49331dd69f31624678f73d9"


def require(value, detail):
    if not value:
        raise RuntimeError(detail)


def hosted_only():
    expected = {
        "GITHUB_REPOSITORY": "Sh1kami/NEXORA", "GITHUB_REF": "refs/heads/preview/rc3-public-safe-unsigned-qa-v4",
        "GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "github-hosted",
        "GITHUB_WORKFLOW_REF": "Sh1kami/NEXORA/.github/workflows/rc3-public-safe-unsigned-qa.yml@refs/heads/preview/rc3-public-safe-unsigned-qa-v4",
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
    old_probe = '            width, height = assert_auxiliary(hwnd)\n            check(set_position(hwnd, None, 0, 0, width + 40, height + 20, 0x0016))\n            time.sleep(.4)\n            assert assert_auxiliary(hwnd) == (width + 40, height + 20)'
    changes += ((old_probe, "            external_widget_probe(hwnd)"),)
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


def widget_geometry(smoke, hwnd):
    c, w = smoke.c, smoke.w
    previous = smoke.set_thread_dpi(c.c_void_p(-4))
    smoke.check(previous)
    try:
        bounds = w.RECT(); smoke.check(smoke.get_rect(hwnd,c.byref(bounds)))
        dpi = smoke.bind(smoke.user,"GetDpiForWindow",w.UINT,w.HWND)(hwnd)
        class MonitorInfo(c.Structure):
            _fields_ = [("cbSize",w.DWORD),("rcMonitor",w.RECT),("rcWork",w.RECT),("dwFlags",w.DWORD)]
        monitor_from = smoke.bind(smoke.user,"MonitorFromWindow",w.HANDLE,w.HWND,w.DWORD)
        get_monitor = smoke.bind(smoke.user,"GetMonitorInfoW",w.BOOL,w.HANDLE,c.POINTER(MonitorInfo))
        monitor=monitor_from(hwnd,2);smoke.check(monitor)
        info=MonitorInfo();info.cbSize=c.sizeof(info);smoke.check(get_monitor(monitor,c.byref(info)))
        rect=lambda r:[r.left,r.top,r.right,r.bottom]
        return {"rect":rect(bounds),"size":[bounds.right-bounds.left,bounds.bottom-bounds.top],
                "dpi":dpi,"monitor":rect(info.rcMonitor),"workArea":rect(info.rcWork),"monitorFlags":info.dwFlags,
                "style":smoke.window_style(hwnd,-16),"extendedStyle":smoke.window_style(hwnd,-20)}
    finally:
        smoke.set_thread_dpi(previous)


def assert_fixed_widget(smoke, hwnd, geometry, zoom):
    require(geometry["dpi"]>0,"Widget DPI missing")
    require(not geometry["style"] & 0x00040000,"Widget unexpectedly resizable (WS_THICKFRAME)")
    scale=geometry["dpi"]/96
    expected=[round(340*zoom*scale),round(230*zoom*scale)]
    require(all(abs(a-b)<=1 for a,b in zip(geometry["size"],expected)),
            "Goals widget fixed zoom dimensions differ: "+json.dumps({"actual":geometry,"expected":expected}))
    previous=smoke.set_thread_dpi(smoke.c.c_void_p(-4));smoke.check(previous)
    try:
        require(list(smoke.assert_auxiliary(hwnd))==geometry["size"],"Widget region/physical extent changed while sampled")
    finally:smoke.set_thread_dpi(previous)


def same_widget_context(a,b):
    return all(a[k]==b[k] for k in ("dpi","monitor","workArea","monitorFlags"))


def external_probe_outcome(before, after, request, ok):
    require(ok,"External SetWindowPos returned failure")
    require(same_widget_context(before,after) and before["rect"][:2]==after["rect"][:2],
            "External probe changed widget monitor, DPI or position")
    if after["size"]==request:return "enlarged"
    if after["size"]==before["size"]:return "retained"
    raise RuntimeError("External probe unexpected size: "+json.dumps({"before":before,"after":after,"requested":request}))



def require_same_external(prior, candidate):
    require(prior["before"]["size"]==candidate["before"]["size"] and same_widget_context(prior["before"],candidate["before"])
            and prior["outcome"]==candidate["outcome"] and prior["after"]["size"]==candidate["after"]["size"],
            "Candidate differs from exact signed RC2 external sizing probe")


def external_widget_probe(smoke, hwnd, evidence, record, key):
    before=widget_geometry(smoke,hwnd);evidence[key]={"before":before};record()
    assert_fixed_widget(smoke,hwnd,before,1)
    requested=[before["size"][0]+40,before["size"][1]+20]
    flags=0x0016 # exactly the pinned old SetWindowPos probe, no move/activate/z-order
    start=time.monotonic()
    previous=smoke.set_thread_dpi(smoke.c.c_void_p(-4));smoke.check(previous)
    try:ok=bool(smoke.set_position(hwnd,None,0,0,*requested,flags))
    finally:smoke.set_thread_dpi(previous)
    time.sleep(.4)
    after=widget_geometry(smoke,hwnd)
    evidence[key].update(requested=requested,setWindowPosResult=ok,flags=flags,
                         elapsedMs=round((time.monotonic()-start)*1000),after=after);record()
    outcome=external_probe_outcome(before,after,requested,ok)
    require(not after["style"] & 0x00040000,"External probe enabled native resize frame")
    previous=smoke.set_thread_dpi(smoke.c.c_void_p(-4));smoke.check(previous)
    try:require(list(smoke.assert_auxiliary(hwnd))==after["size"],"Native region/extent invalid after external size probe")
    finally:smoke.set_thread_dpi(previous)
    evidence[key]["outcome"]=outcome;record();return outcome


def paired_widget_probe(smoke, adapter, desktop, work, dist, prior, result, diagnostics):
    import shutil, sqlite3
    from contextlib import closing
    from urllib.parse import urlsplit
    from stable_upgrade_rehearsal import seed_database,safe_source_environment
    require(adapter.closed_listener("http://127.0.0.1:1"),"Offline proxy port occupied")
    pair=work/"widget-pair";pair.mkdir()
    seed=pair/"seed"/"ledger.sqlite3"
    seed_database(seed,{"source_sha":"658a4c51db11f997d76edd955da7e3b455ece03b","schema":21})
    config=dict(enabled=True,pinned=True,passthrough=False,background=True,outline=True,blur=None,opacity=245,zoom=1.,size=[340,230],position=None)
    layout=[dict(config,passthrough=True),config]
    with closing(sqlite3.connect(seed)) as db,db:
        db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)",{**FIXTURE_PREFS,"ui_star_dismissed":"1","widgets_layout":json.dumps(layout)}.items())
    seed_hash=hashlib.sha256(seed.read_bytes()).hexdigest()
    evidence={"seedSha256":seed_hash,"cases":{}}
    result["widgetGeometryPair"]=evidence
    def record():diagnostics.write_text(json.dumps(result,indent=2),encoding="utf-8")
    record()
    for name,root in (("prior",prior),("candidate",dist)):
        desktop.phase="widget-pair-"+name
        fixture=pair/name;fixture.mkdir();exe=fixture/"Nexora.exe"
        for f in ("Nexora.exe","update.exe","update-recovery.exe"):shutil.copy2(root/f,fixture/f)
        binary=hashlib.sha256(exe.read_bytes()).hexdigest()
        require(binary==hashlib.sha256((root/"Nexora.exe").read_bytes()).hexdigest(),"Paired executable bytes differ")
        if name=="prior":require(binary=="9a4190e98e68824d3726f8ad58eec27d981467ae8ea74799b48143b3d0b01744","Wrong paired signed RC2")
        db=fixture/"nexora-data"/"ledger.sqlite3";db.parent.mkdir();shutil.copy2(seed,db)
        require(hashlib.sha256(db.read_bytes()).hexdigest()==seed_hash,"Paired fixture differs")
        env=safe_source_environment(fixture/"environment")
        env.update(HOME=env["USERPROFILE"],HTTP_PROXY="http://127.0.0.1:1",HTTPS_PROXY="http://127.0.0.1:1",ALL_PROXY="http://127.0.0.1:1",NO_PROXY="localhost,127.0.0.1",WEBVIEW2_USER_DATA_FOLDER=str(adapter.fresh_webview_profile(fixture,"widget-zoom")))
        port=adapter.free_port();case={"binarySha256":binary};evidence["cases"][name]=case;record()
        launched=time.monotonic()
        with adapter.cdp_registry(port),desktop.start(exe,environment={**{k:None for k in os.environ if k not in env},**env}) as process:
            main_title, balance_title, goals_title="NEXORA","NEXORA · Баланс","NEXORA · Цели"
            adapter.wait_for(lambda:{main_title,balance_title,goals_title}<=process.windows().keys(),20,"Paired app-owned widget windows missing")
            case["firstWindowsMs"]=round((time.monotonic()-launched)*1000);record()
            windows=process.windows();hwnd=windows[goals_title];balance=windows[balance_title]
            require(smoke.window_style(balance,-20)&0x0020 and smoke.window_style(balance,-20)&0x0008,"Balance widget lost click-through/topmost")
            external_widget_probe(smoke,hwnd,case,record,"externalProbe")
            if name=="candidate":
                old=evidence["cases"]["prior"]["externalProbe"];new=case["externalProbe"]
                require_same_external(old,new)
            def cdp_up():
                try:
                    with adapter.LOCAL_OPENER.open(f"http://127.0.0.1:{port}/json/version",timeout=1) as response:raw=response.read(65537)
                    require(len(raw)<=65536,"Oversized local debugger metadata");metadata=json.loads(raw);u=urlsplit(metadata.get("webSocketDebuggerUrl", ""))
                    return u.scheme=="ws" and u.hostname in ("localhost","127.0.0.1") and u.port==port and u.path.startswith("/devtools/browser/") and not u.username and not u.password
                except OSError:return False
            adapter.wait_for(cdp_up,60,"Paired local WebView debugger unavailable")
            script=Path(__file__).resolve().with_name("rc3-achievement-native-case.mjs")
            for mode,zoom in (("widget-zoom-130",1.3),("widget-zoom-100",1.)):
                zoom_started=time.monotonic()
                child=subprocess.run(["node",str(script),str(port),"release-qa-account",mode],cwd=script.parent.parent,env=env,capture_output=True,text=True,encoding="utf-8",timeout=45,creationflags=subprocess.CREATE_NO_WINDOW)
                require(child.returncode==0,"Actual local widget preference IPC failed: "+mode)
                def converged():
                    require(process.windows().get(goals_title)==hwnd,"Supported zoom recreated or lost widget HWND")
                    geometry=widget_geometry(smoke,hwnd);case[mode]=geometry;record()
                    expected=[round(340*zoom*geometry["dpi"]/96),round(230*zoom*geometry["dpi"]/96)]
                    return all(abs(a-b)<=1 for a,b in zip(geometry["size"],expected))
                adapter.wait_for(converged,5,"Supported widget zoom failed to converge")
                geometry=case[mode];geometry["elapsedMs"]=round((time.monotonic()-zoom_started)*1000);record()
                assert_fixed_widget(smoke,hwnd,geometry,zoom)
                require(same_widget_context(case["externalProbe"]["before"],geometry) and case["externalProbe"]["before"]["rect"][:2]==geometry["rect"][:2],"Supported zoom moved widget or changed monitor/DPI")
                require(process.windows().get(balance_title)==balance and smoke.window_style(balance,-20)&0x0020 and smoke.window_style(balance,-20)&0x0008,"Supported zoom disturbed independent balance widget")
            smoke.check(smoke.post_message(windows[main_title],0x0010,0,0));process.wait(20000)
        with closing(sqlite3.connect(db)) as conn:
            require(conn.execute("PRAGMA integrity_check").fetchone()==("ok",),"Paired widget database corrupted")
            require(conn.execute("SELECT COUNT(*) FROM cloud_identity").fetchone()==(0,),"Unexpected paired cloud identity")
            require(json.loads(conn.execute("SELECT value FROM local_settings WHERE key='widgets_layout'").fetchone()[0])[1]["zoom"]==1.,"Supported zoom reset not persisted")
        require(hashlib.sha256(exe.read_bytes()).hexdigest()==binary and hashlib.sha256(seed.read_bytes()).hexdigest()==seed_hash,"Paired binary/seed changed")
        case["supportedZoomPassed"]=True;record()
    evidence["pairedExternalOutcome"]=evidence["cases"]["prior"]["externalProbe"]["outcome"]
    evidence["allPassed"]=True;record();return evidence

def run_original(smoke, adapter, work, dist, diagnostics, previous):
    # The only old run_app assertion adapted is external sizing: compare it
    # strictly with the same-host signed RC2 baseline plus actual zoom tests.
    result = {}
    original_desktop = smoke.Desktop
    desktop = adapter.diagnostic_desktop(smoke, work, result, diagnostics, private=False)

    @contextlib.contextmanager
    def desktop_factory():
        with desktop as opened:
            require(opened is desktop and result.get("desktopMode") == "hosted-interactive-default"
                    and result.get("explorerTrayPresent") is True, "Actual Explorer tray desktop required")
            pair=paired_widget_probe(smoke,adapter,desktop,work,dist,previous,result,diagnostics)
            legacy=[]
            result["originalExternalProbes"]=legacy
            def original_external(hwnd):
                case={};legacy.append(case)
                def record():diagnostics.write_text(json.dumps(result,indent=2),encoding="utf-8")
                external_widget_probe(smoke,hwnd,case,record,"probe")
                baseline=pair["cases"]["prior"]["externalProbe"]
                current=case["probe"]
                require_same_external(baseline,current)
            smoke.external_widget_probe=original_external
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
        require(result["widgetGeometryPair"].get("allPassed") is True and len(result["originalExternalProbes"])==2,"Paired geometry and both original probes required")
        proof["widgetGeometryPair"]=result["widgetGeometryPair"]
        proof["originalExternalProbes"]=result["originalExternalProbes"]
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
