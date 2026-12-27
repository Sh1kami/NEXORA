"""Exact unsigned RC3 hosted QA proposal. Disposable GitHub Windows only.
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
BASE='7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf'
CONTROLLER='859ac3930ed49381b14eed7da3ba3f368864db77'
RUN=51963183034
ARTIFACT=17917916635
ARCHIVE_SHA='7cc426686a9b79cdb6ddeb524384fa408b7196f3a6793c37be5c72424dd3bc2e'
ARCHIVE_SIZE=213474024
PROOF_SHA='ae381420048655cd109a39e407adfc2a9d9ffb849613044f85366d7fa761b125'
SIDE_SHA='4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c'
SIDE_SIZE=52503275
EXES={'Nexora.exe':(80753152,'10aaecf1b034d9a92e003a4d558088aae95baf0e3c73c9481569a743b6c0687e'),
 'update.exe':(15457280,'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f'),
 'update-recovery.exe':(15457280,'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f'),
 'Nexora-Setup.exe':(134321215,'8b1d510864853c9c1cd84e066a73a3b0125a2101910ef4739de915649cf67962')}
PUBLISHED_ASSETS={'Nexora.exe': {'id': 947165715, 'bytes': 80753152, 'sha256': '10aaecf1b034d9a92e003a4d558088aae95baf0e3c73c9481569a743b6c0687e'}, 'Nexora-Setup.exe': {'id': 947166247, 'bytes': 134321215, 'sha256': '8b1d510864853c9c1cd84e066a73a3b0125a2101910ef4739de915649cf67962'}, 'update.exe': {'id': 947166011, 'bytes': 15457280, 'sha256': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f'}, 'update-recovery.exe': {'id': 947166118, 'bytes': 15457280, 'sha256': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f'}, 'update-manifest.json': {'id': 947166662, 'bytes': 605, 'sha256': 'f14c0ce4182247710feddcd8a402f025d1e0a2f464ac622f8d01860c15dffbc8'}, 'update-manifest.sig': {'id': 947166708, 'bytes': 89, 'sha256': '7092d3c33e2ae197d7a15ebf46bbc387c82aa9f7e4901e5592f523648340c087'}, 'SHA256SUMS.txt': {'id': 947166758, 'bytes': 496, 'sha256': '7f7c6cf7fb651d9419abb9a6c0e12990d982336e42fcac5aa7cf911fa31fc0fc'}, 'SHA256SUMS.sig': {'id': 947166797, 'bytes': 89, 'sha256': 'ef352851b05a1f7f65d5cfb16d73f1524e6227ddd5c9ffa0da166c7c0a0a4910'}}
NAMES=set(PUBLISHED_ASSETS)
EXPECTED_SIGNED_PROOF={'schema': 1, 'version': '1.0.0-rc.3', 'source_sha': '7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf', 'source_tree': 'c4cc1868642b58714f6478b0fd4c55e48a771880', 'build_run': 51927300514, 'test_run': 51957642914, 'test_attempt': 1, 'test_controller_sha': 'ac729e29e7c8008525d677cb74af11e8f91f29e4', 'test_controller_tree': '8759b737412f6bc5ca8c8e6974b420d4b2594cd4', 'test_artifact_id': 17915723285, 'test_artifact_sha256': '55a3b56475274f139da737e190fb787b12427988e8df079c7adccfeb8e8482f0', 'native_proof_sha256': '3c688e564452036e91cff4fec3d18b2990a27ca7ddb433ec7173e291e58ef980', 'vexora_source_run': 51820613020, 'source_qa_sha': '0731aa50fd51bef9eb686bdc508ef9b3181cecea', 'source_sidecar_proof_sha256': 'b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692', 'unsigned_proof_sha256': '096211131da89d49930dfefaff2ef53283a4962c2269998a637339d2d3c22615', 'controller_sha': '859ac3930ed49381b14eed7da3ba3f368864db77', 'sign_run': 51963183034, 'sign_attempt': 1, 'candidate': {'Nexora.exe': '10aaecf1b034d9a92e003a4d558088aae95baf0e3c73c9481569a743b6c0687e', 'update.exe': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f', 'update-recovery.exe': 'b2a73ef576970b653256312f57bde06f9c3123be5e83017b57ab8c764088f06f', 'Nexora-Setup.exe': '8b1d510864853c9c1cd84e066a73a3b0125a2101910ef4739de915649cf67962', 'update-manifest.json': 'f14c0ce4182247710feddcd8a402f025d1e0a2f464ac622f8d01860c15dffbc8', 'update-manifest.sig': '7092d3c33e2ae197d7a15ebf46bbc387c82aa9f7e4901e5592f523648340c087', 'SHA256SUMS.txt': '7f7c6cf7fb651d9419abb9a6c0e12990d982336e42fcac5aa7cf911fa31fc0fc', 'SHA256SUMS.sig': 'ef352851b05a1f7f65d5cfb16d73f1524e6227ddd5c9ffa0da166c7c0a0a4910'}, 'published': False, 'production_deployed': False, 'real_google': False, 'physical_game': False, 'hardware_blur': False}
KEY_ID='33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86'

def need(ok,msg):
    if not ok: raise RuntimeError(msg)
def sha(data): return hashlib.sha256(data).hexdigest()
def file_sha(path):
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def guard(stage,token=False):
    from rc4_main_qa_binding import guard as guard_binding
    binding=guard_binding(ROOT,token=token)
    need(stage.resolve()==(Path(os.environ['RUNNER_TEMP']).resolve()/'nexora-rc4-exact-prior'),'Invalid stage')
    return binding

def previous_helper():
    spec=importlib.util.spec_from_file_location('previous_pin_helper',ROOT/'packaging/prepare-vexora-entitlement-qa.py')
    mod=importlib.util.module_from_spec(spec);spec.loader.exec_module(mod);return mod

def extract(stage):
    guard(stage);h=previous_helper();archive=stage/'prior.zip'
    from rc4_main_qa_binding import disk
    archive_bytes=disk(archive,ARCHIVE_SIZE)
    need(len(archive_bytes)==ARCHIVE_SIZE and sha(archive_bytes)==ARCHIVE_SHA,'Prior archive changed')
    with zipfile.ZipFile(io.BytesIO(archive_bytes)) as z:
        expected={'signed/'+name for name in NAMES}|{'signed-proof.json'}
        infos=z.infolist()
        need(len(infos)==len(expected) and {i.filename for i in infos}==expected,'Unexpected or duplicate prior archive entry')
        for i in infos:
            need(not i.is_dir() and stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and not i.flag_bits&1 and 0<i.file_size<=135_000_000,'Unsafe prior entry')
        proof=z.read('signed-proof.json')
        need(len(proof)==1891 and sha(proof)==PROOF_SHA,'Signed proof differs')
        p=json.loads(proof.decode('utf-8-sig'))
        from rc4_main_qa_binding import equal
        need(equal(p,EXPECTED_SIGNED_PROOF),'Prior exact signer proof fields differ')
        prior=stage/'signed';prior.mkdir(exist_ok=False)
        for name in NAMES:
            data=z.read('signed/'+name)
            need(sha(data)==p['candidate'][name],'Frozen signed bytes differ: '+name)
            pin=PUBLISHED_ASSETS[name]
            need(len(data)==pin['bytes'] and sha(data)==pin['sha256'],'Exact released RC3 asset differs: '+name)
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
    (stage/'exact-prior-proof.json').write_text(json.dumps({'run':RUN,'artifact':ARTIFACT,'archive_sha256':ARCHIVE_SHA,'signed_proof_sha256':PROOF_SHA,'source':BASE,'sidecar_sha256':sha(side),'sidecar_size':len(side),'source_binaries':p['candidate'],'signer_proof_published':False,'published_release_id':498561221,'published_release_tag':'v1.0.0-rc.3'},indent=2)+'\n',encoding='utf-8')

def clean_env(root):
    from stable_upgrade_rehearsal import safe_source_environment
    env=safe_source_environment(root)
    env.update(HTTP_PROXY='http://127.0.0.1:1',HTTPS_PROXY='http://127.0.0.1:1',ALL_PROXY='http://127.0.0.1:1',NO_PROXY='localhost,127.0.0.1')
    return env

def updater_status_version(status,expected,label):
    need(expected in ('1.0.0-rc.3','1.0.0-rc.4'),'Unexpected expected updater version')
    need(status.returncode==0 and 0<len(status.stdout)<=65536,'Actual updater status failed')
    reply=json.loads(status.stdout.decode('utf-8'))
    need(isinstance(reply,dict) and reply.get('status')=='ready' and reply.get('current_version')==expected,'Actual updater version differs: '+label)
    return reply['current_version']

def migration(stage,candidate,report):
    guard(stage)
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
        expected='1.0.0-rc.3' if label=='prior' else '1.0.0-rc.4'
        for name in ('update.exe','update-recovery.exe'):
            source=exe.parent/name;companion=status_root/name
            need(source.is_file() and not source.is_symlink(),'Missing exact version probe updater')
            shutil.copy2(source,companion)
            need(file_sha(companion)==file_sha(source),'Version probe updater bytes differ')
            if label=='prior':need(file_sha(companion)==EXES[name][1],'Frozen prior updater changed')
            status=subprocess.run([str(companion),'--status'],cwd=status_root,env=env,timeout=30,creationflags=subprocess.CREATE_NO_WINDOW,capture_output=True)
            versions[label][name]=updater_status_version(status,expected,label+'/'+name)
            need(file_sha(companion)==file_sha(source),'Version probe updater changed during status')
    report.write_text(json.dumps({'schema':21,**guard(stage).identity(),'prior':digest['prior'],'candidate':digest['candidate'],'prior_version':'1.0.0-rc.3','candidate_version':'1.0.0-rc.4','updater_versions':versions,'actual_prior_probe':True,'actual_unsigned_candidate_probe':True,'source_db_and_media_untouched':True,'signed_apply_verified':False},indent=2)+'\n',encoding='utf-8')

def achievement(stage,candidate,report):
    """Real app-owned test window, no game, no global key/mouse injection."""
    guard(stage)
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
    script=ROOT/'packaging/rc4-main-achievement-native-case.mjs'
    def command(mode):
        p=subprocess.run(['node',str(script),str(port),ACCOUNT,mode],cwd=ROOT,env=env,capture_output=True,text=True,encoding='utf-8',timeout=45,creationflags=subprocess.CREATE_NO_WINDOW)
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
        from rc4_main_qa_binding import evidence_path
        binding=guard(x.stage)
        filename='rc3-copy-probe.json' if x.action=='migration' else 'achievement-native.json'
        need(x.candidate and x.report and x.candidate.resolve()==binding.package/'Nexora.exe' and x.candidate.is_file() and not x.report.exists() and x.report.resolve()==evidence_path(binding,filename),'Invalid candidate or report')
        x.report.parent.mkdir(parents=True,exist_ok=True)
        (migration if x.action=='migration' else achievement)(x.stage,x.candidate.resolve(),x.report.resolve())
if __name__=='__main__':main()
