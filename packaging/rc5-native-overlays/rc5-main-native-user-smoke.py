"""Stable-only native user-flow smoke on disposable hosted interactive Windows.

Uses real packaged NEXORA.exe, isolated portable SQLite copies, real WebView2
CDP scoped through the already-verified VEXORA hosted policy, and fixed user
scenarios. No external cloud credentials, live account, game or market data.
"""
import argparse
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import tempfile
import uuid

from native_main_visual import HOST_VISUAL_CHECKS, verify_main_surface

ROOT = Path(__file__).resolve().parent.parent
# Exact stable report contract, independently checked by the release gate.
MODES = {
    "fresh": {"languageBeforeServer","recoveryView","startupReadable","localOnboarding","pendingStatic","financeForms","noDonationNavigation","offline","noGame",
              "mainWindowGeometry","mainWindowControls","desktopTransparencySettings","appearancePersisted"} | HOST_VISUAL_CHECKS,
    "upgrade": {"legacyProfile","legacyBalance","legacyStaticUnconfirmed","offline","noGame"},
    "offline": {"localOnboarding","pendingStatic","offlineSyncQueue","offlineMedia","goalStockRental","offline","noGame"},
    "farm-rules": {"localOnboarding","pendingStatic","perJobCalibration","manualCaptureRejected","hunterMethodsSeparate",
                   "offlineRules","exactArticleAndUncertainty","cloudAiRejected","offline","noGame"},
    "resources-admin": {"localOnboarding","pendingStatic","resourceUiCount","resourceReplayAndBounds","finishedReadOnly",
                        "noFinancialMutation","adminUnauthorized","offline","noGame"},
    "resources-reopen": {"resourceRestartPersistence","noFinancialMutation","offline","noGame"},
}


def file_sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def guard_hosted():
    from rc5_main_qa_binding import guard
    return guard(ROOT)


def settings(db, values):
    db.executemany("INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)", values.items())


FIXTURE_SETTINGS = {"ui_locale":"ru","cloud_disabled":"1","cloud_prompt_dismissed":"1",
                    "updates_start":"0","updates_background":"0","close_to_tray":"0",
                    "game_hotkey":"","game_processes":"nexora-qa-never-game.exe","ui_fx_enabled":"0"}


def seed_legacy(db):
    """Actual version-19 schema used by the existing native upgrade scenario."""
    db.parent.mkdir(parents=True)
    account = str(uuid.uuid4())
    with closing(sqlite3.connect(db)) as conn, conn:
        for filename in ["schema.sql", *(f"schema_v{i}.sql" for i in range(2,20))]:
            conn.executescript((ROOT/"src"/filename).read_text(encoding="utf-8"))
        assert conn.execute("PRAGMA user_version").fetchone() == (19,)
        settings(conn,{**FIXTURE_SETTINGS,"active_server":"Phoenix","profile_nickname":"Upgrade QA","ui_advanced":"1"})
        conn.execute("INSERT INTO accounts(id,server,name,available,balance) VALUES(?,'Phoenix','Банк',1,500)",(account,))
        conn.execute("INSERT INTO entries(id,server,kind,amount,credit,date,category,comment) "
                     "VALUES(?,'Phoenix',1,500,?,1,'','')",(str(uuid.uuid4()),account))
    return account


def db_proof(db, mode, account=None):
    with closing(sqlite3.connect(db.as_uri()+"?mode=ro", uri=True)) as conn:
        assert conn.execute("PRAGMA user_version").fetchone() == (21,)
        assert conn.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert conn.execute("SELECT COUNT(*) FROM cloud_identity").fetchone() == (0,)
        assert conn.execute("SELECT value FROM local_settings WHERE key='cloud_disabled'").fetchone() == ("1",)
        assert conn.execute("SELECT value FROM local_settings WHERE key='game_processes'").fetchone() == ("nexora-qa-never-game.exe",)
        assert conn.execute("SELECT COUNT(*) FROM local_settings WHERE key='google_drive_refresh' AND value<>''").fetchone() == (0,)
        if mode == "upgrade":
            assert conn.execute("SELECT balance FROM accounts WHERE id=?",(account,)).fetchone() == (500,)
            assert conn.execute("SELECT COUNT(*) FROM entries").fetchone() == (1,)
            assert conn.execute("SELECT value FROM local_settings WHERE key='ui_advanced'").fetchone() == ("1",)
        elif mode == "fresh":
            assert conn.execute("SELECT SUM(balance) FROM accounts WHERE server='Phoenix'").fetchone() == (243500,)
            assert conn.execute("SELECT COUNT(*) FROM entries WHERE kind IN (2,3)").fetchone() == (2,)
            # The hosted native case creates a legacy transfer purely as a
            # split-wallet fixture; unified posting must not re-write it.
            wallets = dict(conn.execute("SELECT name,balance FROM accounts WHERE server='Phoenix' AND archived=0 AND available=1"))
            assert wallets == {"Банк": -5500, "Наличные": 249000}
            assert conn.execute("SELECT COUNT(*) FROM entries WHERE server='Phoenix' AND voided=0").fetchone() == (3,)
            assert conn.execute("""SELECT d.name,c.name,e.amount FROM entries e
                JOIN accounts d ON d.id=e.debit JOIN accounts c ON c.id=e.credit
                WHERE e.kind=6 AND e.voided=0 AND e.server='Phoenix'""").fetchall() == [("Банк","Наличные",249000)]
            assert conn.execute("""SELECT a.name,e.amount FROM entries e JOIN accounts a ON a.id=e.debit
                WHERE e.kind=3 AND e.voided=0 AND e.server='Phoenix'""").fetchall() == [("Банк",6500)]
            assert conn.execute("SELECT COUNT(*) FROM reconciliations WHERE server='Phoenix' AND difference='0'").fetchone() == (2,)
            # The explicit user-selected desktop opacity/blur survives the
            # real WebView2 reload and native process close.
            stored = dict(conn.execute("SELECT key,value FROM local_settings"))
            assert stored["ui_locale"] == "ru"
            assert stored["ui_window_opacity"] == "65"
            assert stored["ui_glass_system_blur"] == "0"
            assert stored["ui_backdrop_strength"] == "63"
            assert stored["ui_fx_enabled"] == "0"
        elif mode == "offline":
            assert conn.execute("SELECT amount FROM entries WHERE kind=2").fetchone() == (500,)
            assert conn.execute("SELECT COUNT(*) FROM sync_queue").fetchone()[0] > 0
        elif mode in ("resources-admin","resources-reopen"):
            assert conn.execute("SELECT SUM(balance) FROM accounts WHERE server='Phoenix'").fetchone() == (0,)
            assert conn.execute("SELECT COUNT(*) FROM entries").fetchone() == (0,)
            session, = conn.execute("SELECT id FROM farm_sessions WHERE server='Phoenix' AND title='Рыбак' AND state=2").fetchone()
            value, = conn.execute("SELECT value FROM local_settings WHERE key=?",("farm_resources/v1/"+session,)).fetchone()
            stored = json.loads(value)
            assert stored["items"]["рыба"]["count"] == 3
            assert conn.execute("SELECT COUNT(*) FROM sync_queue WHERE entity LIKE '%resource%'").fetchone() == (0,)
    if mode == "upgrade":
        backup, = db.parent.glob("backups/before-v19-*.sqlite3")
        with closing(sqlite3.connect(backup.as_uri()+"?mode=ro", uri=True)) as conn:
            assert conn.execute("PRAGMA integrity_check").fetchone() == ("ok",)
            assert conn.execute("PRAGMA user_version").fetchone() == (19,)
            assert conn.execute("SELECT balance FROM accounts WHERE id=?",(account,)).fetchone() == (500,)


def scenario_reply(raw, mode):
    lines = [line for line in raw.splitlines() if line.strip()]
    assert len(lines) == 1, "Stable native case must emit exactly one sanitized report"
    reply = json.loads(lines[0])
    assert set(reply) == {"mode","success","checks"} and reply["mode"] == mode and reply["success"] is True
    expected=MODES[mode]-(HOST_VISUAL_CHECKS if mode=="fresh" else set())
    assert isinstance(reply["checks"], dict) and set(reply["checks"]) == expected
    assert all(value is True for value in reply["checks"].values())
    return reply["checks"]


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

def main():
    binding = guard_hosted()
    import smoke_windows as smoke
    from vexora_native_smoke import (diagnostic_desktop, fresh_webview_profile, cdp_registry, free_port,
                                    LOCAL_OPENER, wait_for, redact_diagnostics, closed_listener)
    assert closed_listener("http://127.0.0.1:1"), "Offline fixture proxy port occupied"
    parser = argparse.ArgumentParser()
    parser.add_argument("nexora_exe", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    candidate = args.nexora_exe.resolve(strict=True)
    assert candidate.name == "Nexora.exe" and candidate.is_file() and not args.nexora_exe.is_symlink()
    assert candidate==binding.package/"Nexora.exe", "Wrong approved protected binary"
    binary = file_sha(candidate)
    from rc5_main_qa_binding import evidence_path
    report = args.report.resolve()
    assert report==evidence_path(binding,"stable-user-native-report.json"), "Wrong native report location"
    report.parent.mkdir(parents=True, exist_ok=True)
    assert not report.exists(), "Stable QA report already exists"
    result = {"schema":1,**binding.identity(),"binarySha256":binary,"checks":{}}
    target = ROOT/"target"
    target.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="nexora-stable-native-",dir=target,ignore_cleanup_errors=True) as folder:
        work = Path(folder)
        with diagnostic_desktop(smoke,work,result,report,private=False) as desktop:
            for mode in MODES:
                desktop.phase = mode
                fixture = work/("resources-admin" if mode=="resources-reopen" else mode)
                if mode!="resources-reopen":
                    fixture.mkdir()
                    for name in ("local","roaming","temp","profile"):
                        (fixture/name).mkdir()
                exe=fixture/"Nexora.exe"
                if mode!="resources-reopen":
                    shutil.copy2(candidate,exe)
                    # Companion executables are copied only from the same built distribution.
                    for name in ("update.exe","update-recovery.exe"):
                        item=candidate.with_name(name)
                        assert item.is_file() and not item.is_symlink(), "Missing candidate companion"
                        shutil.copy2(item,fixture/name)
                assert file_sha(exe)==binary
                environment={"LOCALAPPDATA":str(fixture/"local"),"APPDATA":str(fixture/"roaming"),
                             "TEMP":str(fixture/"temp"),"TMP":str(fixture/"temp"),"USERPROFILE":str(fixture/"profile"),
                             "HOME":str(fixture/"profile"),
                             "HTTP_PROXY":"http://127.0.0.1:1","HTTPS_PROXY":"http://127.0.0.1:1",
                             "ALL_PROXY":"http://127.0.0.1:1","NO_PROXY":"localhost,127.0.0.1",
                             "NEXORA_GOOGLE_CLIENT_ID":None,"NEXORA_GOOGLE_DESKTOP_SECRET":None,
                             "NEXORA_UPDATE_SIGNING_KEY":None,"GH_TOKEN":None,"GITHUB_TOKEN":None,
                             "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS":None}
                database=fixture/"nexora-data"/"ledger.sqlite3"
                old_account=None
                if mode=="upgrade":
                    old_account=seed_legacy(database)
                elif mode!="resources-reopen":
                    # Let the *actual app* create its own schema. Close it
                    # normally, then set only account-independent isolation preferences.
                    # This is not a fake UI/DB or a completed onboarding.
                    desktop.phase=mode+"-first-startup"
                    smoke.run_app(desktop,exe,environment={**environment,
                        "WEBVIEW2_USER_DATA_FOLDER":str(fresh_webview_profile(fixture,"initial"))},measure=False)
                    with closing(sqlite3.connect(database)) as conn,conn:
                        assert conn.execute("PRAGMA user_version").fetchone()==(21,)
                        assert conn.execute("SELECT COUNT(*) FROM cloud_identity").fetchone()==(0,)
                        assert conn.execute("SELECT COUNT(*) FROM accounts").fetchone()==(0,)
                        # Fresh native QA must exercise the actual first-run
                        # language chooser; other scenarios keep seeded locale.
                        prefs=FIXTURE_SETTINGS.copy()
                        if mode=="fresh":
                            del prefs["ui_locale"]
                            conn.execute("DELETE FROM local_settings WHERE key='ui_locale'")
                        settings(conn,prefs)
                    desktop.phase=mode
                profile=fresh_webview_profile(fixture,mode)
                port=free_port()
                with cdp_registry(port), desktop.start(exe,environment={**environment,
                         "WEBVIEW2_USER_DATA_FOLDER":str(profile)}) as process:
                    def cdp_up():
                        if smoke.wait_process(process.process,0)!=258:
                            process.wait(1)
                            raise RuntimeError("NEXORA exited before stable CDP")
                        try:
                            with LOCAL_OPENER.open(f"http://127.0.0.1:{port}/json/version",timeout=1) as response:
                                raw=response.read(65537)
                                assert len(raw)<=65536
                                metadata=json.loads(raw)
                        except OSError:
                            return False
                        from urllib.parse import urlsplit
                        socket_url=urlsplit(metadata.get("webSocketDebuggerUrl","") or "")
                        assert socket_url.scheme=="ws" and socket_url.hostname in ("127.0.0.1","localhost") and socket_url.port==port
                        assert socket_url.path.startswith("/devtools/browser/") and not socket_url.username and not socket_url.password
                        assert metadata.get("Browser"),"Missing local WebView2 debugger version"
                        return True
                    wait_for(cdp_up,60,"Stable WebView2 debugging port unavailable")
                    # The native runner has no OAuth or GitHub write token in its child environment.
                    runtime={k:os.environ[k] for k in ("SystemRoot","WINDIR","PATH","PATHEXT","SystemDrive","ComSpec","NUMBER_OF_PROCESSORS","PROCESSOR_ARCHITECTURE") if k in os.environ}
                    node_env=node_fixture_env({**runtime,**{key:value for key,value in environment.items() if value is not None}},fixture,"stable-native-user","1.0.0-rc.5")
                    node_env["RC5_NATIVE_EVIDENCE_DIR"]=str(report.parent)
                    child=subprocess.run(["node",str(ROOT/"packaging/rc5-main-native-user-cases.mjs"),str(port),mode],
                        capture_output=True,encoding="utf-8",errors="replace",timeout=240,env=node_env,
                        creationflags=subprocess.CREATE_NO_WINDOW)
                    if child.returncode:
                        raise RuntimeError(redact_diagnostics(child.stderr.encode("utf-8"),work))
                    checks=scenario_reply(child.stdout,mode)
                    hwnd=process.windows().get("NEXORA")
                    assert hwnd,"Actual native main window vanished"
                    if mode == "fresh":
                        # Bind mainWindowGeometry to the real rounded Win32
                        # region at the actual monitor DPI, not just CSS or
                        # a screenshot. Restored straight resize edges must
                        # remain inside the region, all four corners outside.
                        smoke.assert_main_rounded(hwnd)
                        smoke.assert_main_caption_rejection(hwnd)
                        smoke.assert_main_caption_max_restore(hwnd)
                        smoke.assert_main_rounded(hwnd)
                        desktop.phase="fresh-composition"
                        result["visualComposition"]=verify_main_surface(
                            smoke,hwnd,port,node_env,report.parent/"visual",work)
                        smoke.assert_main_rounded(hwnd)
                        checks.update(dict.fromkeys(HOST_VISUAL_CHECKS,True))
                        desktop.phase=mode
                    smoke.check(smoke.post_message(hwnd,0x0010,0,0))
                    process.wait(20000)
                db_proof(database,mode,old_account)
                assert file_sha(exe)==binary and file_sha(candidate)==binary
                result["checks"][mode]={"scenario":checks,"cleanNativeExit":True,"dbIntegrity":True,
                    "noCloudIdentity":True,"freshWebviewProfile":True,
                    "legacyBackupVerified":mode=="upgrade"}
                report.write_text(json.dumps(result,indent=2),encoding="utf-8")
                print("Stable native scenario passed: "+mode,flush=True)
            result["allPassed"]=True
            report.write_text(json.dumps(result,indent=2),encoding="utf-8")
    print("Stable native user workflows passed.",flush=True)


if __name__=="__main__":
    main()
