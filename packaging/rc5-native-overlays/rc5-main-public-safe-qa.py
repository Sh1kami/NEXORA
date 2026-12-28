"""Exact unsigned RC5 hosted QA proposal. Disposable GitHub Windows only.
No OAuth/signing, production cloud, game input, real profiles or release writes.
Download and extract are intentionally separate (token not present in extraction/QA).
"""
from __future__ import annotations
import argparse, base64, hashlib, importlib.util, io, json, os, re, shutil, sqlite3, stat, subprocess, tempfile, time, uuid, zipfile
from pathlib import Path
from contextlib import closing
from urllib.parse import urlsplit
import urllib.request
import urllib.error

ROOT=Path(__file__).resolve().parent.parent
BRANCH='refs/heads/main'
BASE='47fa0a85dbcc084f2f77162e9a85317a3235899a'
CONTROLLER='47c91e51466265b7f25a0212d7de53180333f6c8'
RUN=52047638335
ARTIFACT=17956550578
ARCHIVE_SHA='dfa0ff700c18cf00426beba5766b5441d7ee4a928496cf0ca5291fc525cc6f2d'
ARCHIVE_SIZE=213272405
PROOF_SHA='1fcd3fcae03afc30e8a084b2f5cc69a641df88012cf10cdd3c5db3130f5ab22c'
PROOF_SIZE=2316
SIDE_SHA='4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c'
SIDE_SIZE=52503275
EXES=json.loads(r'''{
  "Nexora-Setup.exe": [
    134226599,
    "bd66bf82aff797a390723edc4406527cae8c8431df65e999a9a790820989d22e"
  ],
  "Nexora.exe": [
    80678912,
    "a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8"
  ],
  "update-recovery.exe": [
    15457792,
    "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56"
  ],
  "update.exe": [
    15457792,
    "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56"
  ]
}''')
PUBLISHED_ASSETS=json.loads(r'''{
  "Nexora-Setup.exe": {
    "bytes": 134226599,
    "id": 950880740,
    "sha256": "bd66bf82aff797a390723edc4406527cae8c8431df65e999a9a790820989d22e"
  },
  "Nexora.exe": {
    "bytes": 80678912,
    "id": 950879556,
    "sha256": "a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8"
  },
  "SHA256SUMS.sig": {
    "bytes": 89,
    "id": 950881345,
    "sha256": "cc14a4877e66e3e739c6039d0a2397332f2e9e21c49ae6efb3658d93ee446fad"
  },
  "SHA256SUMS.txt": {
    "bytes": 496,
    "id": 950881306,
    "sha256": "a30403cd23db033fd64debbca97374b2384989b35f3e00e13f8b7cddb5498bc9"
  },
  "update-manifest.json": {
    "bytes": 605,
    "id": 950881224,
    "sha256": "68aad84780f3aaaf06b4b98d5bd23b7ab31f390c5a9e352c2c452f6dc7a8c3a7"
  },
  "update-manifest.sig": {
    "bytes": 89,
    "id": 950881254,
    "sha256": "d89148ed70928fa378cc2d744a053c52c32a7727bee6ba82bf2b4eba3f14f88e"
  },
  "update-recovery.exe": {
    "bytes": 15457792,
    "id": 950880625,
    "sha256": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56"
  },
  "update.exe": {
    "bytes": 15457792,
    "id": 950880525,
    "sha256": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56"
  }
}''')
NAMES=set(PUBLISHED_ASSETS)
EXPECTED_SIGNED_PROOF=json.loads(r'''{
  "schema": 1,
  "version": "1.0.0-rc.4",
  "source_sha": "47fa0a85dbcc084f2f77162e9a85317a3235899a",
  "source_tree": "5e1b278842cf6cd5ec3161647c888adf52afefbe",
  "build_run": 52033211291,
  "test_run": 52043963969,
  "test_attempt": 1,
  "test_controller_sha": "62351307b4a55af0539fccf6c58d949dadda1b77",
  "test_controller_tree": "45a23b8d642dd07511731beccd1a5a16a512f3b0",
  "test_artifact_id": 17950505211,
  "test_artifact_sha256": "7a5c77bdd6d1311d26d3f1117174d54db969cfa84d6526d91593d31151666b51",
  "native_proof_sha256": "a17ce183ae11acebc15d61411bed9df417b7a60dacc93ecc3330f3ab7d50da50",
  "vexora_source_run": 51820613020,
  "source_check": {
    "archive_bytes": 794,
    "archive_sha256": "ef139316300209712e7a59c58c65f1d502b49786b6edc8187d73a7ee73cb7e66",
    "artifact_id": 17941669629,
    "attempt": 1,
    "controller_sha": "3704a89226b4dbc2c707f1929c85651f48cb62c5",
    "controller_tree": "4128caf526ae66e8d8a8ea145374bbcb96be56aa",
    "job": 160844703407,
    "report_sha256": "cf651ae2010b67794286662f03f4792d09938c23ba7bc024d905d1d1518c5741",
    "run": 52020873753,
    "workflow": 469678832
  },
  "source_sidecar_proof_sha256": "b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692",
  "unsigned_proof_sha256": "911cc3952f6d541401dbf866cb0ac9ffe5271526cb579c5e31b6e069e9c5e16d",
  "controller_sha": "47c91e51466265b7f25a0212d7de53180333f6c8",
  "sign_run": 52047638335,
  "sign_attempt": 1,
  "candidate": {
    "Nexora.exe": "a95b17b14f2d1fb2e2f003f7f54f160f1d20f012c9d2931e563311de742f6ec8",
    "update.exe": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56",
    "update-recovery.exe": "3765faecf086971c2563a1073e8fe2b6e718ef7367a31c2d8362c707d8a6ef56",
    "Nexora-Setup.exe": "bd66bf82aff797a390723edc4406527cae8c8431df65e999a9a790820989d22e",
    "update-manifest.json": "68aad84780f3aaaf06b4b98d5bd23b7ab31f390c5a9e352c2c452f6dc7a8c3a7",
    "update-manifest.sig": "d89148ed70928fa378cc2d744a053c52c32a7727bee6ba82bf2b4eba3f14f88e",
    "SHA256SUMS.txt": "a30403cd23db033fd64debbca97374b2384989b35f3e00e13f8b7cddb5498bc9",
    "SHA256SUMS.sig": "cc14a4877e66e3e739c6039d0a2397332f2e9e21c49ae6efb3658d93ee446fad"
  },
  "published": false,
  "production_deployed": false,
  "real_google": false,
  "physical_game": false,
  "hardware_blur": false
}''')
KEY_ID='33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86'

def need(ok,msg):
    if not ok: raise RuntimeError(msg)
def sha(data): return hashlib.sha256(data).hexdigest()
def file_sha(path):
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def guard(stage,token=False):
    from rc5_main_qa_binding import guard as guard_binding
    binding=guard_binding(ROOT,token=token)
    need(stage.resolve()==(Path(os.environ['RUNNER_TEMP']).resolve()/'nexora-rc5-exact-prior'),'Invalid stage')
    return binding

def previous_helper():
    spec=importlib.util.spec_from_file_location('previous_pin_helper',ROOT/'packaging/prepare-vexora-entitlement-qa.py')
    mod=importlib.util.module_from_spec(spec);spec.loader.exec_module(mod);return mod

def extract(stage):
    guard(stage);h=previous_helper();archive=stage/'prior.zip'
    from rc5_main_qa_binding import disk
    archive_bytes=disk(archive,ARCHIVE_SIZE)
    need(len(archive_bytes)==ARCHIVE_SIZE and sha(archive_bytes)==ARCHIVE_SHA,'Prior archive changed')
    with zipfile.ZipFile(io.BytesIO(archive_bytes)) as z:
        expected={'signed/'+name for name in NAMES}|{'signed-proof.json'}
        infos=z.infolist()
        need(len(infos)==len(expected) and {i.filename for i in infos}==expected,'Unexpected or duplicate prior archive entry')
        for i in infos:
            size=PROOF_SIZE if i.filename=='signed-proof.json' else PUBLISHED_ASSETS[i.filename[7:]]['bytes']
            need(not i.is_dir() and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and not i.flag_bits&1 and i.file_size==size,'Unsafe prior entry')
        proof=z.read('signed-proof.json')
        need(len(proof)==PROOF_SIZE and sha(proof)==PROOF_SHA,'Signed proof differs')
        from rc5_main_qa_binding import equal,load_json
        p=load_json(proof)
        need(equal(p,EXPECTED_SIGNED_PROOF),'Prior exact signer proof fields differ')
        prior=stage/'signed';prior.mkdir(exist_ok=False)
        for name in NAMES:
            data=z.read('signed/'+name)
            need(sha(data)==p['candidate'][name],'Frozen signed bytes differ: '+name)
            pin=PUBLISHED_ASSETS[name]
            need(len(data)==pin['bytes'] and sha(data)==pin['sha256'],'Exact released RC4 asset differs: '+name)
            with (prior/name).open('xb') as f:f.write(data)
    app=(prior/'Nexora.exe').read_bytes()
    side=h.extract_sidecar(app,SIDE_SHA,SIDE_SIZE)
    with (stage/'VEXORA-0.1.0-Portable.exe').open('xb') as f:f.write(side)
    # Audited pinned wheel from the existing native visual harness, no token.
    wheel=h.opened(h.PILLOW_URL,7284777)
    need(len(wheel)==7284777 and sha(wheel)==h.PILLOW_SHA,'Pillow wheel mismatch')
    wheels=stage/'wheelhouse';wheels.mkdir(exist_ok=False)
    (wheels/h.PILLOW).write_bytes(wheel)
    (stage/'nexora-pillow.txt').write_text('Pillow==13.0.0 --hash=sha256:'+h.PILLOW_SHA+'\n',encoding='ascii')
    (stage/'exact-prior-proof.json').write_text(json.dumps({'run':RUN,'artifact':ARTIFACT,'archive_sha256':ARCHIVE_SHA,'signed_proof_sha256':PROOF_SHA,'source':BASE,'sidecar_sha256':sha(side),'sidecar_size':len(side),'source_binaries':p['candidate'],'signer_proof_published':False,'published_release_id':499279025,'published_release_tag':'v1.0.0-rc.4'},indent=2)+'\n',encoding='utf-8')

def clean_env(root):
    from stable_upgrade_rehearsal import safe_source_environment
    env=safe_source_environment(root)
    env.update(HTTP_PROXY='http://127.0.0.1:1',HTTPS_PROXY='http://127.0.0.1:1',ALL_PROXY='http://127.0.0.1:1',NO_PROXY='localhost,127.0.0.1')
    return env

def updater_status_version(status,expected,label):
    need(expected in ('1.0.0-rc.4','1.0.0-rc.5'),'Unexpected expected updater version')
    need(status.returncode==0 and 0<len(status.stdout)<=65536,'Actual updater status failed')
    reply=json.loads(status.stdout.decode('utf-8'))
    need(isinstance(reply,dict) and reply.get('status')=='ready' and reply.get('current_version')==expected,'Actual updater version differs: '+label)
    return reply['current_version']

def migration(stage,candidate,report):
    binding=guard(stage)
    need(candidate.resolve(strict=True)==binding.package/'Nexora.exe' and candidate.is_file() and not candidate.is_symlink() and file_sha(candidate)==binding.files['Nexora.exe'],'Wrong exact unsigned RC5 migration binary')
    from stable_upgrade_rehearsal import seed_database,verify_database
    h=previous_helper(); prior=stage/'signed'/'Nexora.exe'
    need(file_sha(prior)==EXES['Nexora.exe'][1],'Prior binary changed after verification')
    pin={'source_sha':BASE,'schema':21}
    root=stage/'copy-migration';root.mkdir(exist_ok=False)
    original=root/'untouched'/'ledger.sqlite3';seed_database(original,pin)
    sentinel=original.parent/'media.bin';sentinel.write_bytes(b'Synthetic offline media')
    before=(file_sha(original),file_sha(sentinel))
    digest={}
    versions={}
    for label,exe in [('prior',prior),('candidate',candidate)]:
        fixture=root/label;fixture.mkdir();target=fixture/'Nexora.exe';shutil.copy2(exe,target)
        control=fixture/'.nexora-update';control.mkdir()
        (control/'transaction.json').write_text('{}',encoding='ascii')
        shutil.copy2(original,control/'probe.sqlite3')
        env=clean_env(fixture/'environment')
        run=subprocess.run([str(target),'--update-probe'],cwd=fixture,env=env,timeout=70,creationflags=subprocess.CREATE_NO_WINDOW)
        need(run.returncode==0 and (control/'probe.ready').is_file(),'Actual WebView/SQLite probe failed: '+label)
        verify_database(control/'probe.sqlite3',21)
        need((file_sha(original),file_sha(sentinel))==before,'Probe mutated untouched data/media')
        digest[label]=file_sha(target)
        # Use the actual frozen prior/candidate companion binaries with their
        # exact app in a separate disposable folder. --status is read-only,
        # does not check the network and has no signed receipt or user profile.
        status_root=fixture/'version-check';status_root.mkdir()
        shutil.copy2(exe,status_root/'Nexora.exe')
        need(file_sha(status_root/'Nexora.exe')==digest[label],'Version probe app bytes differ')
        versions[label]={}
        expected='1.0.0-rc.4' if label=='prior' else '1.0.0-rc.5'
        for name in ('update.exe','update-recovery.exe'):
            source=exe.parent/name;companion=status_root/name
            need(source.is_file() and not source.is_symlink(),'Missing exact version probe updater')
            shutil.copy2(source,companion)
            need(file_sha(companion)==file_sha(source),'Version probe updater bytes differ')
            if label=='prior':need(file_sha(companion)==EXES[name][1],'Frozen prior updater changed')
            else:need(file_sha(companion)==binding.files[name],'Frozen candidate updater changed')
            status=subprocess.run([str(companion),'--status'],cwd=status_root,env=env,timeout=30,creationflags=subprocess.CREATE_NO_WINDOW,capture_output=True)
            versions[label][name]=updater_status_version(status,expected,label+'/'+name)
            need(file_sha(companion)==file_sha(source),'Version probe updater changed during status')
    report.write_text(json.dumps({'schema':21,**guard(stage).identity(),'prior':digest['prior'],'candidate':digest['candidate'],'prior_version':'1.0.0-rc.4','candidate_version':'1.0.0-rc.5','updater_versions':versions,'actual_prior_probe':True,'actual_unsigned_candidate_probe':True,'source_db_and_media_untouched':True,'signed_apply_verified':False},indent=2)+'\n',encoding='utf-8')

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

def achievement(stage,candidate,report):
    """Real app-owned test window, no game, no global key/mouse injection."""
    binding=guard(stage)
    need(candidate.resolve(strict=True)==binding.package/'Nexora.exe' and candidate.is_file() and not candidate.is_symlink() and file_sha(candidate)==binding.files['Nexora.exe'],'Wrong exact unsigned RC5 achievement binary')
    from stable_upgrade_rehearsal import seed_database, ACCOUNT
    import smoke_windows as sm
    from vexora_native_smoke import diagnostic_desktop,fresh_webview_profile,cdp_registry,free_port,LOCAL_OPENER,wait_for,closed_listener
    need(closed_listener('http://127.0.0.1:1'),'offline proxy port occupied')
    work=stage/'achievement-native';work.mkdir(exist_ok=False)
    fixture=work/'fixture';fixture.mkdir();exe=fixture/'Nexora.exe';shutil.copy2(candidate,exe)
    database=fixture/'nexora-data'/'ledger.sqlite3';seed_database(database,{'source_sha':BASE,'schema':21})
    with closing(sqlite3.connect(database)) as conn,conn:
        conn.executemany('INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)',[('ui_locale','ru'),('achievement_notices','1'),('ui_star_dismissed','1')])
    result={**guard(stage).identity(),'binarySha256':file_sha(candidate),'physicalGame':False,'hardwareBlur':False,'checks':{}}
    env=clean_env(fixture/'environment')
    # LoggedDesktop strips None explicitly. Keep all relevant variables from isolated fixture.
    env.update(WEBVIEW2_USER_DATA_FOLDER=str(fresh_webview_profile(fixture,'achievement')))
    port=free_port()
    get_fg=sm.bind(sm.user,'GetForegroundWindow',sm.w.HWND)
    set_fg=sm.bind(sm.user,'SetForegroundWindow',sm.w.BOOL,sm.w.HWND)
    send=sm.bind(sm.user,'SendMessageTimeoutW',sm.c.c_ssize_t,sm.w.HWND,sm.w.UINT,sm.w.WPARAM,sm.w.LPARAM,sm.w.UINT,sm.w.UINT,sm.c.POINTER(sm.c.c_size_t))
    send_post=sm.bind(sm.user,'PostMessageW',sm.w.BOOL,sm.w.HWND,sm.w.UINT,sm.w.WPARAM,sm.w.LPARAM)
    def cdp_up():
        try:
            with LOCAL_OPENER.open('http://127.0.0.1:'+str(port)+'/json/version',timeout=1) as resp:
                metadata=json.loads(resp.read(65537))
            u=urlsplit(metadata.get('webSocketDebuggerUrl',''))
            return u.scheme=='ws' and u.hostname in ('localhost','127.0.0.1') and u.port==port and u.path.startswith('/devtools/browser/')
        except OSError:return False
    script=ROOT/'packaging/rc5-main-achievement-native-case.mjs'
    def command(mode):
        node_env=node_fixture_env(env,fixture,'achievement','1.0.0-rc.5')
        p=subprocess.run(['node',str(script),str(port),ACCOUNT,mode],cwd=ROOT,env=node_env,capture_output=True,text=True,encoding='utf-8',timeout=45,creationflags=subprocess.CREATE_NO_WINDOW)
        need(p.returncode==0,'Actual local IPC milestone fixture failed: '+mode)
    with diagnostic_desktop(sm,work,result,report,private=False) as desktop:
        desktop.phase='native-achievement'
        with cdp_registry(port),desktop.start(exe,environment={**{key:None for key in os.environ if key not in env},**env}) as process:
            wait_for(cdp_up,60,'local WebView debugger not ready')
            wait_for(lambda:bool(process.windows().get('NEXORA')),20,'app-owned main window missing')
            main=process.windows()['NEXORA']
            set_fg(main)
            wait_for(lambda:get_fg()==main,5,'owned main window could not be activated; do not claim focus proof')
            command('unlock')
            seen=None;start=time.monotonic()
            while time.monotonic()-start<20 and seen is None:
                need(get_fg()==main,'Owned foreground changed before popup')
                seen=process.windows().get('NEXORA · Achievement');time.sleep(.05)
            need(bool(seen),'Actual milestone popup never appeared')
            style=sm.window_style(seen,-20)
            need(style&0x08000000 and style&0x00000008 and style&0x00000080,'Missing NOACTIVATE/TOPMOST/TOOLWINDOW')
            response=sm.c.c_size_t()
            need(send(seen,0x0021,0,0,0x2,1000,sm.c.byref(response)) and response.value==3,'WM_MOUSEACTIVATE must return MA_NOACTIVATE')
            until=time.monotonic()+24
            while time.monotonic()<until and 'NEXORA · Achievement' in process.windows():
                need(get_fg()==main,'Popup stole foreground')
                time.sleep(.05)
            need('NEXORA · Achievement' not in process.windows() and get_fg()==main,'Popup timeout/foreground proof failed')
            command('recross')
            end=time.monotonic()+4
            while time.monotonic()<end:
                need('NEXORA · Achievement' not in process.windows() and get_fg()==main,'Duplicate unlock or lost foreground')
                time.sleep(.1)
            need(send_post(main,0x0010,0,0),'Could not close owned app window')
            process.wait(20000)
    with closing(sqlite3.connect(database)) as conn:
        need(conn.execute('PRAGMA integrity_check').fetchone()==('ok',),'Milestone fixture SQLite corrupt')
        need(conn.execute("SELECT value FROM local_settings WHERE key='achievement_seen/Phoenix/capital-1'").fetchone()==('1',),'Missing durable unlock')
    result['checks']={k:True for k in ['actualLocalUnlock','separateTopmostNoActivateWindow','ownedForegroundUnchanged','nativeMouseActivateRejected','timeout','noDuplicateRecross','durableUnlock','sqliteIntegrity']}
    report.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')

def main():
    a=argparse.ArgumentParser();a.add_argument('action',choices=['extract','migration','achievement']);a.add_argument('--stage',type=Path,required=True);a.add_argument('--candidate',type=Path);a.add_argument('--report',type=Path);x=a.parse_args()
    if x.action=='extract':extract(x.stage)
    else:
        from rc5_main_qa_binding import evidence_path
        binding=guard(x.stage)
        filename='rc4-copy-probe.json' if x.action=='migration' else 'achievement-native.json'
        need(x.candidate and x.report and x.candidate.resolve()==binding.package/'Nexora.exe' and x.candidate.is_file() and not x.report.exists() and x.report.resolve()==evidence_path(binding,filename),'Invalid candidate or report')
        x.report.parent.mkdir(parents=True,exist_ok=True)
        (migration if x.action=='migration' else achievement)(x.stage,x.candidate.resolve(),x.report.resolve())
if __name__=='__main__':main()
