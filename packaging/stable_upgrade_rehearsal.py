"""Actual local signed upgrade via frozen public release recovery binaries.

Hosted Windows only. Python is invoked after the Node harness verifies the original
release pins AND both signatures against the frozen production public key. No
real profile, account, network update, signing, install location or GUI input.
The old updater runs its actual candidate WebView/SQLite probe on a copied DB.
"""
from contextlib import closing
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess

ROOT = Path(__file__).resolve().parent.parent
PINS_FILE = ROOT / 'packaging/legacy-upgrade-pins.json'
APP, UPDATER, RECOVERY = 'Nexora.exe', 'update.exe', 'update-recovery.exe'
PACKAGE_NAMES = {APP, UPDATER, 'update-manifest.json', 'update-manifest.sig'}
CHECKS = {'oldVersionRecognized','tamperedRejected','tamperedPreserved','candidateVerified',
          'applied','newBinariesExact','dataUnchanged','backupVerified','mediaUnchanged',
          'historyVerified','recoveryRefreshed','journalCleared'}
ACCOUNT, ENTRY = 'release-qa-account', 'release-qa-entry'
SETTINGS = {'active_server':'Phoenix','profile_nickname':'Offline Release QA','ui_advanced':'1',
            'cloud_disabled':'1','updates_start':'0','updates_background':'0','close_to_tray':'0',
            'game_hotkey':'','game_processes':'nexora-release-qa-never-game.exe','ui_effects':'minimal'}


def need(condition, message):
    if not condition:
        raise RuntimeError(message)


def digest(path):
    with Path(path).open('rb') as stream:
        return hashlib.file_digest(stream,'sha256').hexdigest()


def pins():
    return json.loads(PINS_FILE.read_text(encoding='utf-8'))


def safe_source_environment(root):
    env={name:os.environ[name] for name in ('SystemRoot','WINDIR','PATH','PATHEXT','SystemDrive','ComSpec',
         'NUMBER_OF_PROCESSORS','PROCESSOR_ARCHITECTURE') if name in os.environ}
    for name in ('LOCALAPPDATA','APPDATA','USERPROFILE','TEMP','TMP','WEBVIEW2_USER_DATA_FOLDER'):
        path=root/name.lower()
        path.mkdir(exist_ok=True,parents=True)
        env[name]=str(path)
    return env


def historical_sql(source, filename):
    need(re.fullmatch(r'[0-9a-f]{40}',source) and re.fullmatch(r'schema(?:_v[0-9]+)?\.sql',filename),
         'Invalid historical fixture source')
    result=subprocess.run(['git','show',f'{source}:src/{filename}'],cwd=ROOT,
                          check=True,capture_output=True,timeout=20)
    return result.stdout.decode('utf-8')


def seed_database(path, pin, load_sql=historical_sql):
    """Create only a synthetic offline DB using the immutable old source's SQL."""
    path.parent.mkdir(parents=True,exist_ok=False)
    with closing(sqlite3.connect(path)) as db, db:
        for name in ['schema.sql',*(f'schema_v{i}.sql' for i in range(2,pin['schema']+1))]:
            db.executescript(load_sql(pin['source_sha'],name))
        need(db.execute('PRAGMA user_version').fetchone()==(pin['schema'],),'Historical fixture schema mismatch')
        db.executemany('INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)',SETTINGS.items())
        db.execute('INSERT INTO accounts(id,server,name,available,balance) VALUES(?,?,?,?,?)',
                   (ACCOUNT,'Phoenix','Offline Bank',1,500))
        db.execute('INSERT INTO entries(id,server,kind,amount,credit,date,category,comment) VALUES(?,?,?,?,?,?,?,?)',
                   (ENTRY,'Phoenix',1,500,ACCOUNT,1,'Fixture','Signed update QA'))
    verify_database(path,pin['schema'])


def verify_database(path, schema):
    need(path.is_file() and not path.is_symlink(),'Expected synthetic database missing')
    with closing(sqlite3.connect(path.resolve().as_uri()+'?mode=ro',uri=True)) as db:
        need(db.execute('PRAGMA user_version').fetchone()==(schema,),'Synthetic database schema changed')
        need(db.execute('PRAGMA integrity_check').fetchone()==('ok',),'Synthetic database integrity failed')
        need(db.execute('SELECT server,balance FROM accounts WHERE id=?',(ACCOUNT,)).fetchone()==('Phoenix',500),
             'Synthetic account changed')
        need(db.execute('SELECT id,amount,credit FROM entries').fetchall()==[(ENTRY,500,ACCOUNT)],'Synthetic journal changed')
        actual=dict(db.execute('SELECT key,value FROM local_settings'))
        need(all(actual.get(key)==value for key,value in SETTINGS.items()),'Synthetic preferences changed')


def verified_prior(directory,pin):
    need(directory.is_dir(),'Pinned old directory missing')
    for name, (_,size,sha) in pin['assets'].items():
        file=directory/name
        need(file.is_file() and not file.is_symlink() and file.stat().st_size==size and digest(file)==sha,
             'Previously signed release asset changed')


def command(executable, env, *args, expected_status, expected_exit=0):
    """No shell, no service credentials, only the explicit verification/apply/history CLI."""
    try:
        completed=subprocess.run([str(executable),*args],cwd=executable.parent,env=env,encoding='utf-8',
                                 errors='strict',capture_output=True,timeout=110,
                                 creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
    except subprocess.TimeoutExpired:
        raise RuntimeError('Legacy updater did not complete within deadline') from None
    need(completed.returncode==expected_exit,'Legacy updater exited unexpectedly')
    lines=completed.stdout.strip().splitlines()
    need(bool(lines),'Legacy updater returned no JSON status')
    try:
        messages=[json.loads(line) for line in lines]
    except ValueError:
        raise RuntimeError('Legacy updater returned malformed status') from None
    need(all(isinstance(value,dict) for value in messages),'Malformed legacy updater reply')
    result=messages[-1]
    need(result.get('status')==expected_status,'Legacy updater status mismatch: '+expected_status)
    return result


def candidate_state(candidate):
    return {name:digest(candidate/name) for name in sorted(PACKAGE_NAMES|{RECOVERY,'SHA256SUMS.txt','SHA256SUMS.sig','Nexora-Setup.exe'})}


def run_one(prior, candidate, root, old, pin, version, state):
    verified_prior(prior,pin)
    root.mkdir(exist_ok=False)
    installation=root/'isolated installation';installation.mkdir()
    env=safe_source_environment(root/'profile')
    for name in (APP,UPDATER,RECOVERY):
        shutil.copy2(prior/name,installation/name)
    control=installation/'.nexora-update';control.mkdir()
    shutil.copy2(prior/'update-manifest.json',control/'installed-manifest.json')
    shutil.copy2(prior/'update-manifest.sig',control/'installed-manifest.sig')
    db=installation/'nexora-data'/'ledger.sqlite3'
    seed_database(db,pin)
    media=db.parent/'photos'/'release-qa-sentinel.bin';media.parent.mkdir()
    media.write_bytes(b'Offline synthetic media sentinel; no user content')
    db_hash,media_hash=digest(db),digest(media)
    before={name:digest(installation/name) for name in (APP,UPDATER,RECOVERY)}
    recovery=installation/RECOVERY
    status=command(recovery,env,'--history',expected_status='ready')
    need(status.get('current_version')==old,'Original updater did not recognize old version')
    verified=command(recovery,env,'--verify-package','--package',str(candidate),expected_status='verified')
    need(verified.get('version')==version,'Original updater verified wrong candidate version')
    tampered=root/'tampered';tampered.mkdir()
    # Alter the exact signed manifest but not its associated signature. The old
    # recovery must reject before opening/replacing managed binary/data files.
    (tampered/'update-manifest.json').write_bytes((candidate/'update-manifest.json').read_bytes()+b' ')
    shutil.copy2(candidate/'update-manifest.sig',tampered/'update-manifest.sig')
    command(recovery,env,'--apply','--package',str(tampered),'--no-restart',expected_status='invalid_signature',expected_exit=1)
    need({name:digest(installation/name) for name in before}==before and digest(db)==db_hash and digest(media)==media_hash,
         'Rejected package changed existing installation')
    applied=command(recovery,env,'--apply','--package',str(candidate),'--no-restart',expected_status='success')
    need(applied.get('latest_version')==version,'Wrong applied version')
    need(all(digest(installation/name)==state[name] for name in (APP,UPDATER)), 'Installed binary differs from candidate')
    need(digest(db)==db_hash and digest(media)==media_hash,'Actual update modified original DB/media')
    verify_database(db,pin['schema'])
    # The old updater has actually run the candidate's WebView/SQL migration
    # probe on a SQLite copy before returning success; the original DB remains
    # intact until normal first launch. Validate independent backup contents.
    verify_database(control/'ledger-before-update.sqlite3',pin['schema'])
    need(not (control/'transaction.json').exists(),'Successful update left a transaction journal')
    history=command(installation/UPDATER,env,'--history',expected_status='ready')
    need(history.get('current_version')==version and bool(history.get('history')),'New updater history unavailable')
    latest=history['history'][0]
    need((latest.get('from'),latest.get('to'),latest.get('result'))==(old,version,'updated'),'Wrong upgrade history')
    # New updater refreshes the old recovery from the signed installed receipt.
    need(digest(recovery)==state[RECOVERY],'Recovery did not refresh to exact new bytes')
    need(digest(db)==db_hash and digest(media)==media_hash,'Recovery refresh changed original DB/media')
    need(candidate_state(candidate)==state,'Candidate distribution changed during rehearsal')
    return {'prior_source_sha':pin['source_sha'],'prior_app_sha256':before[APP],
            'prior_recovery_sha256':before[RECOVERY],'input_schema':pin['schema'],
            'checks':dict.fromkeys(sorted(CHECKS),True)}


def main():
    need(os.name=='nt' and os.environ.get('GITHUB_ACTIONS')=='true' and
         os.environ.get('RUNNER_ENVIRONMENT')=='github-hosted','Hosted disposable Windows only')
    source=os.environ.get('GITHUB_SHA','');need(bool(re.fullmatch(r'[0-9a-f]{40}',source)),'Exact build source required')
    need(__debug__,'Do not suppress QA assertions')
    parser=argparse.ArgumentParser();parser.add_argument('--candidate',type=Path,required=True)
    parser.add_argument('--prior',type=Path,required=True);parser.add_argument('--version',required=True)
    parser.add_argument('--report',type=Path,required=True);args=parser.parse_args()
    candidate,prior=args.candidate.resolve(),args.prior.resolve()
    # Prior and installation are scoped to the uniquely allocated runner temp
    # folder owned by the Node harness, never arbitrary user installations.
    runner=Path(os.environ['RUNNER_TEMP']).resolve()
    need(prior.is_relative_to(runner) and prior.name.startswith('nexora-stable-upgrade-') and
         not candidate.is_relative_to(prior) and not prior.is_relative_to(candidate),'Invalid disposable upgrade scope')
    need(re.fullmatch(r'\d+\.\d+\.\d+',args.version) is not None,'Stable candidate version only')
    pinmap=pins();state=candidate_state(candidate)
    results={old:run_one(prior/('published-'+old),candidate,prior/('test-'+old),old,pin,args.version,state)
             for old,pin in pinmap.items()}
    report={'schema':1,'source_sha':source,'version':args.version,'candidate':state,'prior_pins_sha256':digest(PINS_FILE),
            'legacy':results,'host':'github-hosted-windows','status':'verified'}
    args.report.parent.mkdir(parents=True,exist_ok=True)
    with args.report.open('x',encoding='utf-8') as stream:json.dump(report,stream,indent=2);stream.write('\n')
    print('Verified signed local apply, rejection, backup, recovery and preserved data from v0.5.3 and RC13.')


if __name__=='__main__':main()
