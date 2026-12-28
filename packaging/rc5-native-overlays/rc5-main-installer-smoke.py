"""Exact RC5 unsigned QA overlay. Preserves reviewed legacy fixture modernization and pairs actual signed RC4 with unsigned RC5 on disposable hosted Windows."""
import contextlib
import csv
import functools
import hashlib
import io
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import tempfile
import textwrap
import time
import types

SMOKE_PIN = "59a8a498212666fd47fe502e96aee2c4e9b40622192bb1d6849cb1d0d62756c5"
DESKTOP_PIN = "bea12a32dab24da89102433e6de6d8d17de60599d49331dd69f31624678f73d9"


def require(value, detail):
    if not value:
        raise RuntimeError(detail)


def hosted_only():
    from rc5_main_qa_binding import guard
    guard(Path(__file__).resolve().parent.parent)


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
    require(head == "6699a99e25f2aacb98e293d3efe3298ba28c7ed4", "Candidate HEAD changed before installer QA")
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
    # Check the actual isolated per-user uninstall entry after each installer
    # completes, within the original finally/uninstall cleanup. No product or
    # original pinned smoke file is modified.
    changes += (
        (
            '        if previous:\n            assert sha256(installed / "Nexora.exe") == sha256(previous / "Nexora.exe")',
            '        if previous:\n            record_installed_version(key, "prior", installed, previous / "Nexora-Setup.exe")\n            assert sha256(installed / "Nexora.exe") == sha256(previous / "Nexora.exe")'
        ),
        (
            '        assert (installed / "nexora-installed").exists()',
            '        record_installed_version(key, "candidate", installed, dist / "Nexora-Setup.exe")\n        assert (installed / "nexora-installed").exists()'
        ),
    )

    old_probe = '            width, height = assert_auxiliary(hwnd)\n            check(set_position(hwnd, None, 0, 0, width + 40, height + 20, 0x0016))\n            time.sleep(.4)\n            assert assert_auxiliary(hwnd) == (width + 40, height + 20)'
    changes += ((old_probe, "            external_widget_probe(hwnd, first_window, time.perf_counter()-started-first_window)"),)
    for old, new in changes:
        require(source.count(old) == 1, "Exact reviewed smoke fixture hunk missing or ambiguous")
        source = source.replace(old, new, 1)
    return source


def prior_widget_sequence_source(source):
    start='        exe = Path(shutil.copy2(dist / "Nexora.exe", temp))'
    end='        verify_installer(desktop, dist, temp, previous)'
    require(source.count(start)==1 and source.count(end)==1,"Exact original widget sequence boundaries missing")
    a,b=source.index(start),source.index(end)
    require(a<b,"Exact original widget sequence order changed")
    sequence=textwrap.dedent(source[a:b])
    require(sequence.count('run_app(desktop, exe')==3 and sequence.count('verify_game_mode(desktop, exe, database)')==1,"Exact original game/widget sequence changed")
    return "\n\ndef prior_widget_sequence(desktop, dist, temp):\n"+textwrap.indent(sequence,"    ")+"    return {\"single_window\":main_window,\"with_widgets\":widgets,\"tray_background\":background,\"repeat_with_widgets\":repeat,\"schema\":schema}\n"


def load_modernized_smoke(path):
    # Keep module name and __file__ pointing at the genuine candidate source
    # so its migration scripts and the adapter use their original resolution.
    require("smoke_windows" not in sys.modules, "Unexpected preloaded smoke module")
    module = types.ModuleType("smoke_windows")
    module.__file__ = str(path)
    module.__package__ = ""
    module.FIXTURE_PREFS = FIXTURE_PREFS.copy()
    source = modernize_fixture_source(path.read_bytes())
    source += prior_widget_sequence_source(source)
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



def external_probe_differences(prior, candidate):
    """Only differences in the existing strict synthetic external sizing gate."""
    fields = [("before", k) for k in
              ("size", "dpi", "monitor", "workArea", "monitorFlags")]
    fields += [("after", "size"), ("final", "size")]
    fields += [(phase, key) for phase in ("before", "after", "final")
               for key in ("style", "extendedStyle")]
    differences = {}
    for phase, key in fields:
        old, new = prior[phase][key], candidate[phase][key]
        if old != new:
            differences[phase + "." + key] = [old, new]
    for key in ("outcome", "finalOutcome"):
        old, new = prior[key], candidate[key]
        if old != new:
            differences[key] = [old, new]
    return differences


def require_same_external(prior, candidate):
    differences = external_probe_differences(prior, candidate)
    if differences:
        # Existing synthetic geometry only; stderr survives redirected success JSON.
        print("RC5_EXTERNAL_SIZING_DIFF " + json.dumps(differences, sort_keys=True),
              file=sys.stderr, flush=True)
    require(prior["before"]["size"]==candidate["before"]["size"] and same_widget_context(prior["before"],candidate["before"])
            and prior["outcome"]==candidate["outcome"] and prior["after"]["size"]==candidate["after"]["size"]
            and prior["finalOutcome"]==candidate["finalOutcome"] and prior["final"]["size"]==candidate["final"]["size"]
            and all(prior[phase][key]==candidate[phase][key] for phase in ("before","after","final") for key in ("style","extendedStyle")),
            "Candidate differs from exact signed RC4 external sizing probe")


def external_widget_probe(smoke, hwnd, evidence, record, key, visible_at=None):
    before=widget_geometry(smoke,hwnd);evidence[key]={"before":before};record()
    assert_fixed_widget(smoke,hwnd,before,1)
    requested=[before["size"][0]+40,before["size"][1]+20]
    flags=0x0016 # exactly the pinned old SetWindowPos probe, no move/activate/z-order
    start=time.monotonic()
    if visible_at is not None:evidence[key]["firstVisibleToCallMs"]=round((time.perf_counter()-visible_at)*1000)
    previous=smoke.set_thread_dpi(smoke.c.c_void_p(-4));smoke.check(previous)
    try:ok=bool(smoke.set_position(hwnd,None,0,0,*requested,flags))
    finally:smoke.set_thread_dpi(previous)
    returned=time.monotonic();entry=evidence[key]
    entry.update(requested=requested,setWindowPosResult=ok,flags=flags,callElapsedMs=round((returned-start)*1000),samples=[]);record()
    # One external call only. Keep the original .4s observation as a hard
    # comparable verdict, and also require the same settled 2s outcome.
    for target in (0.,.1,.4,1.,2.):
        remaining=returned+target-time.monotonic()
        if remaining>0:time.sleep(remaining)
        after=widget_geometry(smoke,hwnd)
        elapsed=round((time.monotonic()-returned)*1000)
        entry["samples"].append({"targetMs":round(target*1000),"elapsedMs":elapsed,"geometry":after});record()
        require(same_widget_context(before,after) and before["rect"][:2]==after["rect"][:2] and not after["style"]&0x00040000
                and before["style"]==after["style"] and before["extendedStyle"]==after["extendedStyle"],
                "External probe changed monitor/DPI/position/native window styles")
        if target in (.4,2.):require(round(target*1000)-2<=elapsed<=round(target*1000)+250,"External probe timing evidence outside bounded observation window")
        if target in (.4,2.):
            outcome=external_probe_outcome(before,after,requested,ok)
            if target==.4:entry.update(after=after,outcome=outcome,elapsedMs=round((time.monotonic()-start)*1000))
            else:entry.update(final=after,finalOutcome=outcome)
            record()
            previous=smoke.set_thread_dpi(smoke.c.c_void_p(-4));smoke.check(previous)
            try:require(list(smoke.assert_auxiliary(hwnd))==after["size"],"Native region/extent invalid after external size probe")
            finally:smoke.set_thread_dpi(previous)
    return entry["outcome"]


def fixture_context(database, inspect_probe=False):
    import sqlite3
    from contextlib import closing
    require(database.is_file() and not database.is_symlink(),"Synthetic original widget ledger unavailable")
    with closing(sqlite3.connect(database.resolve().as_uri()+"?mode=ro",uri=True,timeout=2)) as db:
        keys=("game_widgets","game_processes","game_hotkey","close_to_tray","cloud_disabled","ui_fx_enabled","ui_advanced","widgets_layout")
        settings=dict(db.execute("SELECT key,value FROM local_settings WHERE key IN ("+",".join("?" for _ in keys)+")",keys))
        schema=db.execute("PRAGMA user_version").fetchone()[0]
    process_name=settings.pop("game_processes","")
    synthetic=bool(re.fullmatch(r"nexora-game-probe-[0-9a-f]{8}\.exe",process_name))
    require(synthetic or process_name=="nexora-qa-never-game.exe","Unexpected nonfixture game process setting")
    layout=json.loads(settings.pop("widgets_layout","[]"))
    require(len(layout)>=2 and len(layout)<=10,"Unexpected synthetic widget layout")
    allowed=("enabled","pinned","passthrough","opacity","zoom","background","outline","blur","size","position")
    settings["widgets"]=[{key:row.get(key) for key in allowed} for row in layout[:2]]
    settings["gameProcessKind"]="synthetic-ping" if synthetic else "fixture-disabled"
    settings["schema"]=schema
    if inspect_probe:
        # Filter to the exact harmless fixture executable, never inspect real game processes.
        active=False
        if synthetic:
            child=subprocess.run(["tasklist.exe","/FI","IMAGENAME eq "+process_name,"/FO","CSV","/NH"],capture_output=True,text=True,errors="replace",timeout=10,creationflags=subprocess.CREATE_NO_WINDOW)
            require(child.returncode==0,"Synthetic game probe observation unavailable")
            active=any(row and row[0].casefold()==process_name.casefold() for row in csv.reader(child.stdout.splitlines()))
        settings["syntheticProbeAlive"]=active
    return settings


def require_same_original_context(prior,candidate):
    require(prior["context"]==candidate["context"] and prior["beforeLaunch"]==candidate["beforeLaunch"]
            and prior["beforeProbe"]==candidate["beforeProbe"] and prior["afterProbe"]==candidate["afterProbe"],
            "Original synthetic widget/game context differs from exact signed RC4")
    require_same_external(prior["probe"],candidate["probe"])


def paired_window_failure_evidence(smoke, process, db, phase, binary, elapsed_ms):
    """Only synthetic app-owned presence and process state; no raw titles or profile data."""
    import sqlite3
    from contextlib import closing
    require(phase in ("prior", "candidate"), "Invalid paired diagnostic phase")
    report={"schema":1,"gate":"paired-app-owned-windows","phase":phase,
            "version":"1.0.0-rc.4" if phase=="prior" else "1.0.0-rc.5",
            "binarySha256":binary,"deadlineMs":20000,"elapsedMs":max(0,min(120000,int(elapsed_ms))),
            "processState":"unavailable","exitCode":None,
            "mainVisible":None,"balanceVisible":None,"goalsVisible":None,
            "otherVisibleTitleCount":None,"syntheticFixtureReadable":False,
            "schema21":None,"activeServerPhoenix":None,"cloudDisabled":None,
            "widgetLayoutAtLeastTwo":None,"balanceEnabled":None,"goalsEnabled":None,
            "balancePassThrough":None,"goalsPassThrough":None}
    try:
        wait=smoke.wait_process(process.process,0)
        if wait==258:report["processState"]="running"
        elif wait==0:
            report["processState"]="exited"
            code=smoke.w.DWORD()
            if smoke.exit_code(process.process,smoke.c.byref(code)):
                report["exitCode"]=int(code.value)
    except Exception:
        pass
    try:
        windows=set(process.windows())
        known={"NEXORA","NEXORA · Баланс","NEXORA · Цели"}
        for key,title in (("mainVisible","NEXORA"),("balanceVisible","NEXORA · Баланс"),("goalsVisible","NEXORA · Цели")):
            report[key]=title in windows
        report["otherVisibleTitleCount"]=min(100,len(windows-known))
    except Exception:
        pass
    try:
        with closing(sqlite3.connect(db.resolve().as_uri()+"?mode=ro",uri=True,timeout=.25)) as conn:
            schema=conn.execute("PRAGMA user_version").fetchone()
            prefs=dict(conn.execute("SELECT key,value FROM local_settings WHERE key IN ('active_server','cloud_disabled','widgets_layout')"))
        report["syntheticFixtureReadable"]=True
        report["schema21"]=schema==(21,)
        report["activeServerPhoenix"]=prefs.get("active_server")=="Phoenix"
        report["cloudDisabled"]=prefs.get("cloud_disabled")=="1"
        layouts=json.loads(prefs.get("widgets_layout","null"))
        report["widgetLayoutAtLeastTwo"]=isinstance(layouts,list) and len(layouts)>=2
        if report["widgetLayoutAtLeastTwo"] and all(isinstance(v,dict) for v in layouts[:2]):
            report["balanceEnabled"]=layouts[0].get("enabled") is True
            report["goalsEnabled"]=layouts[1].get("enabled") is True
            report["balancePassThrough"]=layouts[0].get("passthrough") is True
            report["goalsPassThrough"]=layouts[1].get("passthrough") is True
    except Exception:
        pass
    return report


def record_paired_window_failure(smoke, process, db, phase, binary, launched):
    # Emit the bounded synthetic diagnostic independently of failed final proof.
    # Never turn a failing gate into a success if diagnostic collection fails.
    try:
        report=paired_window_failure_evidence(smoke,process,db,phase,binary,round((time.monotonic()-launched)*1000))
        message=json.dumps(report,ensure_ascii=True,separators=(",",":"))
        print("native | paired-widget-failure "+message,flush=True)
        path=Path(os.environ["RUNNER_TEMP"])/"rc5-paired-widget-failure.json"
        with path.open("x",encoding="utf-8",newline="\n") as out:
            out.write(message+"\n")
    except Exception:
        print("native | paired-widget-failure evidence unavailable",flush=True)


def node_fixture_env(env, fixture, kind, version):
    # Deliberately inherit only fixed hosted identity into the local Node case,
    # never into the candidate process and never any token/provider credential.
    keys = ("GITHUB_REPOSITORY", "GITHUB_REPOSITORY_ID", "GITHUB_REF", "GITHUB_ACTIONS", "RUNNER_ENVIRONMENT", "GITHUB_WORKFLOW_REF", "GITHUB_EVENT_NAME", "GITHUB_RUN_ATTEMPT", "GITHUB_SHA", "GITHUB_WORKFLOW_SHA", "RC5_APPROVED_CONTROLLER_SHA", "RUNNER_TEMP",)
    out={**env, **{k:os.environ[k] for k in keys}}
    out.update(RC5_NATIVE_FIXTURE_ROOT=str(fixture.resolve(strict=True)),
               RC5_NATIVE_FIXTURE_KIND=kind, RC5_NATIVE_FIXTURE_VERSION=version)
    forbidden=("NEXORA_GOOGLE_CLIENT_ID","NEXORA_GOOGLE_DESKTOP_SECRET","NEXORA_UPDATE_SIGNING_KEY",
               "GH_TOKEN","GITHUB_TOKEN","QA_ARTIFACT_TOKEN","ACTIONS_RUNTIME_TOKEN","ACTIONS_ID_TOKEN_REQUEST_TOKEN")
    if any(out.get(k) for k in forbidden):raise RuntimeError("Credential in synthetic Node fixture")
    return out

def paired_widget_probe(smoke, adapter, desktop, work, dist, prior, result, diagnostics):
    import shutil, sqlite3
    from contextlib import closing
    from urllib.parse import urlsplit
    from stable_upgrade_rehearsal import seed_database,safe_source_environment
    require(adapter.closed_listener("http://127.0.0.1:1"),"Offline proxy port occupied")
    pair=work/"widget-pair";pair.mkdir()
    seed=pair/"seed"/"ledger.sqlite3"
    seed_database(seed,{"source_sha":"47fa0a85dbcc084f2f77162e9a85317a3235899a","schema":21})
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
        if name=="prior":require(binary=="a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8","Wrong paired signed RC4")
        db=fixture/"nexora-data"/"ledger.sqlite3";db.parent.mkdir();shutil.copy2(seed,db)
        require(hashlib.sha256(db.read_bytes()).hexdigest()==seed_hash,"Paired fixture differs")
        env=safe_source_environment(fixture/"environment")
        env.update(HOME=env["USERPROFILE"],HTTP_PROXY="http://127.0.0.1:1",HTTPS_PROXY="http://127.0.0.1:1",ALL_PROXY="http://127.0.0.1:1",NO_PROXY="localhost,127.0.0.1",WEBVIEW2_USER_DATA_FOLDER=str(adapter.fresh_webview_profile(fixture,"widget-zoom")))
        port=adapter.free_port();case={"binarySha256":binary};evidence["cases"][name]=case;record()
        launched=time.monotonic()
        with adapter.cdp_registry(port),desktop.start(exe,environment={**{k:None for k in os.environ if k not in env},**env}) as process:
            main_title, balance_title, goals_title="NEXORA","NEXORA · Баланс","NEXORA · Цели"
            try:
                adapter.wait_for(lambda:{main_title,balance_title,goals_title}<=process.windows().keys(),20,"Paired app-owned widget windows missing")
            except AssertionError:
                record_paired_window_failure(smoke,process,db,name,binary,launched)
                raise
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
            script=Path(__file__).resolve().with_name("rc5-main-achievement-native-case.mjs")
            for mode,zoom in (("widget-zoom-130",1.3),("widget-zoom-100",1.)):
                zoom_started=time.monotonic()
                node_env=node_fixture_env(env,fixture,"widget-pair","1.0.0-rc.4" if name=="prior" else "1.0.0-rc.5")
                child=subprocess.run(["node",str(script),str(port),"release-qa-account",mode],cwd=script.parent.parent,env=node_env,capture_output=True,text=True,encoding="utf-8",timeout=45,creationflags=subprocess.CREATE_NO_WINDOW)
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

def installed_display_version(registry, key, expected):
    require(key == r"Software\Microsoft\Windows\CurrentVersion\Uninstall\NEXORA.Desktop_is1"
            and expected in ("1.0.0-rc.4", "1.0.0-rc.5"), "Unexpected installer registry probe scope")
    found = []
    # HKCU may share the uninstall entry across WOW64 views. Require every
    # existing exact view to contain the same semantic version; no broad scan.
    for view in (registry.KEY_WOW64_32KEY, registry.KEY_WOW64_64KEY):
        try:
            opened = registry.OpenKey(registry.HKEY_CURRENT_USER, key, access=registry.KEY_READ | view)
        except FileNotFoundError:
            # Missing key in one view is allowed only when another exact view exists.
            continue
        with opened as entry:
            value, kind = registry.QueryValueEx(entry, "DisplayVersion")
            require(kind == registry.REG_SZ and value == expected, "Actual installed DisplayVersion differs")
            found.append(view)
    require(bool(found), "Actual installed DisplayVersion missing")
    return {"displayVersion": expected, "registryViews": found}


def run_original(smoke, adapter, work, dist, diagnostics, previous):
    # The only old run_app assertion adapted is external sizing: compare it
    # strictly with the same-host signed RC4 baseline plus actual zoom tests.
    result = {}
    original_desktop = smoke.Desktop
    desktop = adapter.diagnostic_desktop(smoke, work, result, diagnostics, private=False)

    @contextlib.contextmanager
    def desktop_factory():
        with desktop as opened:
            require(opened is desktop and result.get("desktopMode") == "hosted-interactive-default"
                    and result.get("explorerTrayPresent") is True, "Actual Explorer tray desktop required")
            pair=paired_widget_probe(smoke,adapter,desktop,work,dist,previous,result,diagnostics)
            controls=[];legacy=[]
            result["priorOriginalExternalProbes"]=controls
            result["originalExternalProbes"]=legacy
            def record():diagnostics.write_text(json.dumps(result,indent=2),encoding="utf-8")
            def original_external(hwnd, first_window, elapsed_since_visible, observations, baseline=None):
                visible_at=time.perf_counter()-elapsed_since_visible
                require(len(observations)<2,"Unexpected additional original widget probe")
                context="initial" if not observations else "postGame"
                database=desktop.widget_database
                case={"context":context,"firstWindowsMs":round(first_window*1000),"beforeLaunch":desktop.widget_before_launch,"beforeProbe":fixture_context(database)}
                observations.append(case);record()
                try:external_widget_probe(smoke,hwnd,case,record,"probe",visible_at=visible_at)
                finally:
                    try:case["afterProbe"]=fixture_context(database,inspect_probe=True)
                    except Exception as error:case["afterProbeError"]=type(error).__name__
                    record()
                require("afterProbe" in case,"Original post-probe fixture context unavailable")
                if baseline is not None:require_same_original_context(baseline[len(observations)-1],case)
            smoke.external_widget_probe=lambda hwnd,first_window,elapsed:original_external(hwnd,first_window,elapsed,controls)
            desktop.widget_phase_prefix="signed-prior-original/"
            prior_dir=work/"signed-prior-original";prior_dir.mkdir()
            result["priorOriginalSequence"]=smoke.prior_widget_sequence(desktop,previous,prior_dir)
            prior_binary=hashlib.sha256((prior_dir/"Nexora.exe").read_bytes()).hexdigest()
            require(prior_binary=="a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8","Exact signed RC4 original-sequence binary changed")
            result["priorOriginalSequence"]["binarySha256"]=prior_binary
            require(len(controls)==2 and result["priorOriginalSequence"].get("schema")==21,"Exact signed RC4 original widget/game sequence incomplete")
            record()
            desktop.widget_phase_prefix="candidate-original/"
            smoke.external_widget_probe=lambda hwnd,first_window,elapsed:original_external(hwnd,first_window,elapsed,legacy,controls)
            yield opened

    def record_installed_version(key, label, installed, setup):
        require(label in ("prior", "candidate"), "Unknown installer version case")
        expected = "1.0.0-rc.4" if label == "prior" else "1.0.0-rc.5"
        expected_setup = (previous if label == "prior" else dist) / "Nexora-Setup.exe"
        require(setup == expected_setup and setup.is_file() and not setup.is_symlink(), "Unexpected installer version source")
        cases = result.setdefault("installerVersionPair", {})
        require(label not in cases and (label == "prior" or "prior" in cases), "Installer version checks must occur in upgrade order")
        cases[label] = installed_display_version(smoke.winreg, key, expected)
        cases[label]["setupSha256"] = hashlib.sha256(setup.read_bytes()).hexdigest()
        cases[label]["installedBinarySha256"] = hashlib.sha256((installed / "Nexora.exe").read_bytes()).hexdigest()
        diagnostics.write_text(json.dumps(result, indent=2), encoding="utf-8")

    smoke.record_installed_version = record_installed_version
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
                desktop.phase = getattr(desktop,"widget_phase_prefix","")+phase
                widget_titles=(args[2] if len(args)>2 else kwargs.get("widget_titles",())) if phase=="run_app" else ()
                if widget_titles:
                    exe=args[1] if len(args)>1 else kwargs["exe"]
                    desktop.widget_database=exe.parent/"nexora-data"/"ledger.sqlite3"
                    desktop.widget_before_launch=fixture_context(desktop.widget_database,inspect_probe=True)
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
        require(result["widgetGeometryPair"].get("allPassed") is True and len(result["originalExternalProbes"])==2 and len(result["priorOriginalExternalProbes"])==2,"Paired geometry and both original contexts required")
        require(set(result.get("installerVersionPair", {})) == {"prior", "candidate"},
                "Actual installed RC4 and RC5 version evidence missing")
        proof["installerVersionPair"] = result["installerVersionPair"]
        proof["widgetGeometryPair"]=result["widgetGeometryPair"]
        proof["priorOriginalSequence"]=result["priorOriginalSequence"]
        proof["priorOriginalExternalProbes"]=result["priorOriginalExternalProbes"]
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
        del smoke.record_installed_version
        for name, function in original_functions.items():
            setattr(smoke, name, function)


def main():
    hosted_only()
    require(len(sys.argv) == 6, "Candidate checkout, dist, frozen signed RC4, proof and diagnostics paths required")
    candidate, dist = [Path(v).resolve(strict=True) for v in sys.argv[1:3]]
    from rc5_main_qa_binding import guard, evidence_path
    binding=guard(candidate)
    require(dist==binding.package,"Wrong authenticated protected package")
    previous=Path(sys.argv[3]).resolve(strict=True)
    expected_prior=(Path(os.environ["RUNNER_TEMP"])/"nexora-rc5-exact-prior"/"signed").resolve(strict=True)
    require(previous==expected_prior, "Only frozen signed RC4 prior is allowed")
    for filename,digest in (("Nexora.exe","a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8"),("Nexora-Setup.exe","bd66bf82aff797a390723edc4406527cae8c8431df65e999a9a790820989d22e"),("update.exe","3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56"),("update-recovery.exe","3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56")):
        path=previous/filename
        require(path.is_file() and not path.is_symlink() and hashlib.sha256(path.read_bytes()).hexdigest()==digest,"Wrong frozen prior binary: "+filename)
    proof, diagnostics = [Path(v).resolve() for v in sys.argv[4:6]]
    require(proof==evidence_path(binding,"installer-smoke.json") and diagnostics==evidence_path(binding,"installer-diagnostics.json"),"Wrong evidence destination")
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
    with tempfile.TemporaryDirectory(prefix="rc5-installer-qa-", dir=runner_temp, ignore_cleanup_errors=True) as folder:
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
            result.update(binding.identity())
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
