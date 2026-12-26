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
BRANCH='refs/heads/preview/rc3-versioned-rp-unsigned-qa-v1'
BASE='658a4c51db11f997d76edd955da7e3b455ece03b'
CONTROLLER='ce9ec0513315a765e356da51534282f9e5a9420b'
RUN=51856221766
ARTIFACT=17878245484
ARCHIVE_SHA='7dfc0a1a827a6aa673a8f59ddcc8ba82362ae190e3b7863dfff5aecb767527ca'
ARCHIVE_SIZE=213417748
PROOF_SHA='e3ee4d76604adc8141aba4b20cedbff3bcb7c3028e729b9ab7c461020ed3d4dc'
SIDE_SHA='4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c'
SIDE_SIZE=52503275
EXES={'Nexora.exe':(80707072,'9a4190e98e68824d3726f8ad58eec27d981467ae8ea74799b48143b3d0b01744'),
 'update.exe':(15452160,'e6975e3bdf55293baad85aa71b22312e7b2de58d80e16b32291bc895ec9211f0'),
 'update-recovery.exe':(15452160,'e6975e3bdf55293baad85aa71b22312e7b2de58d80e16b32291bc895ec9211f0'),
 'Nexora-Setup.exe':(134299235,'14d4248d2d48e22398712c7abfdf5c3e048bcdbb3ede9e8e3a310de633edb4c5')}
NAMES=set(EXES)|{'update-manifest.json','update-manifest.sig','SHA256SUMS.txt','SHA256SUMS.sig'}
KEY_ID='33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86'

def need(ok,msg):
    if not ok: raise RuntimeError(msg)
def sha(data): return hashlib.sha256(data).hexdigest()
def file_sha(path):
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def guard(stage,token=False):
    need(os.name=='nt' and __debug__ and os.environ.get('GITHUB_ACTIONS')=='true' and os.environ.get('RUNNER_ENVIRONMENT')=='github-hosted' and os.environ.get('GITHUB_REPOSITORY')=='Sh1kami/NEXORA' and os.environ.get('GITHUB_REF')==BRANCH,'Disposable exact hosted QA branch only')
    need(stage.resolve().is_relative_to(Path(os.environ['RUNNER_TEMP']).resolve()) and stage.name=='nexora-rc3-exact-prior','Invalid stage')
    for name in ('NEXORA_GOOGLE_CLIENT_ID','NEXORA_GOOGLE_DESKTOP_SECRET','NEXORA_UPDATE_SIGNING_KEY','GH_TOKEN','GITHUB_TOKEN'):
        need(not os.environ.get(name),'Unexpected credential: '+name)
    need(bool(os.environ.get('QA_ARTIFACT_TOKEN'))==token,'Artifact token is restricted to download')
    key=base64.b64decode(os.environ.get('NEXORA_UPDATE_PUBLIC_KEY',''),validate=True)
    need(len(key)==32 and sha(key)==KEY_ID,'Production public verification key changed')

def previous_helper():
    spec=importlib.util.spec_from_file_location('previous_pin_helper',ROOT/'packaging/prepare-vexora-entitlement-qa.py')
    mod=importlib.util.module_from_spec(spec);spec.loader.exec_module(mod);return mod

def download(stage):
    guard(stage,True);h=previous_helper()
    run=h.api_json('/runs/'+str(RUN))
    need(run.get('id')==RUN and run.get('head_sha')==CONTROLLER and run.get('head_branch')=='main' and run.get('event')=='workflow_dispatch' and run.get('run_attempt')==1 and run.get('conclusion')=='success' and run.get('path')=='.github/workflows/rc2-signed-candidate.yml','Wrong RC2 sign run')
    jobs=h.api_json('/runs/'+str(RUN)+'/attempts/1/jobs').get('jobs',[])
    need(any(j.get('name')=='sign' and j.get('conclusion')=='success' for j in jobs),'RC2 signed job not complete')
    item=h.api_json('/artifacts/'+str(ARTIFACT));wr=item.get('workflow_run',{})
    need(item.get('id')==ARTIFACT and item.get('name')=='nexora-rc2-signed-candidate-not-a-release' and item.get('size_in_bytes')==ARCHIVE_SIZE and item.get('digest')=='sha256:'+ARCHIVE_SHA and item.get('expired') is False and wr.get('id')==RUN and wr.get('head_sha')==CONTROLLER,'Wrong prior archive; no fallback')
    opener=urllib.request.build_opener(h.NoRedirect())
    try:
        with opener.open(urllib.request.Request(h.API+'/artifacts/'+str(ARTIFACT)+'/zip',headers=h.auth_headers()),timeout=120):raise RuntimeError('Expected temporary archive redirect')
    except urllib.error.HTTPError as e:
        need(e.code==302,'Artifact redirect failed');url=e.headers.get('Location','')
    parts=urlsplit(url);need(parts.scheme=='https' and parts.hostname and not parts.username and not parts.password,'Unsafe redirect')
    # No auth header is forwarded to the temporary storage URL.
    data=h.opened(url,ARCHIVE_SIZE)
    need(len(data)==ARCHIVE_SIZE and sha(data)==ARCHIVE_SHA,'Prior ZIP bytes changed')
    stage.mkdir(exist_ok=False);(stage/'prior.zip').write_bytes(data)

def extract(stage):
    guard(stage);h=previous_helper();archive=stage/'prior.zip'
    need(archive.is_file() and archive.stat().st_size==ARCHIVE_SIZE and file_sha(archive)==ARCHIVE_SHA,'Prior archive changed')
    with zipfile.ZipFile(archive) as z:
        expected={'signed/'+name for name in NAMES}|{'signed-proof.json'}
        infos=z.infolist()
        need(len(infos)==len(expected) and {i.filename for i in infos}==expected,'Unexpected or duplicate prior archive entry')
        for i in infos:
            need(not i.is_dir() and not stat.S_ISLNK(i.external_attr>>16) and i.file_size<=135_000_000,'Unsafe prior entry')
        proof=z.read('signed-proof.json')
        need(len(proof)==1268 and sha(proof)==PROOF_SHA,'Signed proof differs')
        p=json.loads(proof.decode('utf-8-sig'))
        need(p.get('version')=='1.0.0-rc.2' and p.get('source_sha')==BASE and p.get('controller_sha')==CONTROLLER and p.get('published') is False and set(p.get('candidate',{}))==NAMES,'Prior proof provenance differs')
        prior=stage/'signed';prior.mkdir(exist_ok=False)
        for name in NAMES:
            data=z.read('signed/'+name)
            need(sha(data)==p['candidate'][name],'Frozen signed bytes differ: '+name)
            if name in EXES:need((len(data),sha(data))==EXES[name],'Exact released binary differs: '+name)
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
    (stage/'exact-prior-proof.json').write_text(json.dumps({'run':RUN,'artifact':ARTIFACT,'archive_sha256':ARCHIVE_SHA,'signed_proof_sha256':PROOF_SHA,'source':BASE,'sidecar_sha256':sha(side),'sidecar_size':len(side),'source_binaries':p['candidate'],'published':False},indent=2)+'\n',encoding='utf-8')

def clean_env(root):
    from stable_upgrade_rehearsal import safe_source_environment
    env=safe_source_environment(root)
    env.update(HTTP_PROXY='http://127.0.0.1:1',HTTPS_PROXY='http://127.0.0.1:1',ALL_PROXY='http://127.0.0.1:1',NO_PROXY='localhost,127.0.0.1')
    return env

def updater_status_version(status,expected,label):
    need(expected in ('1.0.0-rc.2','1.0.0-rc.3'),'Unexpected expected updater version')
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
        expected='1.0.0-rc.2' if label=='prior' else '1.0.0-rc.3'
        for name in ('update.exe','update-recovery.exe'):
            source=exe.parent/name;companion=status_root/name
            need(source.is_file() and not source.is_symlink(),'Missing exact version probe updater')
            shutil.copy2(source,companion)
            need(file_sha(companion)==file_sha(source),'Version probe updater bytes differ')
            if label=='prior':need(file_sha(companion)==EXES[name][1],'Frozen prior updater changed')
            status=subprocess.run([str(companion),'--status'],cwd=status_root,env=env,timeout=30,creationflags=subprocess.CREATE_NO_WINDOW,capture_output=True)
            versions[label][name]=updater_status_version(status,expected,label+'/'+name)
            need(file_sha(companion)==file_sha(source),'Version probe updater changed during status')
    report.write_text(json.dumps({'schema':21,'prior':digest['prior'],'candidate':digest['candidate'],'prior_version':'1.0.0-rc.2','candidate_version':'1.0.0-rc.3','updater_versions':versions,'actual_prior_probe':True,'actual_unsigned_candidate_probe':True,'source_db_and_media_untouched':True,'signed_apply_verified':False},indent=2)+'\n',encoding='utf-8')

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
    result={'sourceSha':os.environ['GITHUB_SHA'],'binarySha256':file_sha(candidate),'physicalGame':False,'hardwareBlur':False,'checks':{}}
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
    script=ROOT/'packaging/rc3-achievement-native-case.mjs'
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
    a=argparse.ArgumentParser();a.add_argument('action',choices=['download','extract','migration','achievement']);a.add_argument('--stage',type=Path,required=True);a.add_argument('--candidate',type=Path);a.add_argument('--report',type=Path);x=a.parse_args()
    if x.action=='download':download(x.stage)
    elif x.action=='extract':extract(x.stage)
    else:
        need(x.candidate and x.report and x.candidate.resolve()==(ROOT/'dist/Nexora.exe').resolve() and x.candidate.is_file() and not x.report.exists(),'Invalid candidate or report')
        x.report.parent.mkdir(parents=True,exist_ok=True)
        (migration if x.action=='migration' else achievement)(x.stage,x.candidate.resolve(),x.report.resolve())
if __name__=='__main__':main()
