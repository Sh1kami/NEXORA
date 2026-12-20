"""Run signed-client Google Drive and AI checks against an explicitly selected QA profile."""
from contextlib import closing
import json
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import sys

from live_update_windows import check_cdp, wait_until
from smoke_windows import Desktop, run_app


def main():
    original, output, endpoint = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3]
    resume=len(sys.argv)>4
    executable=Path(sys.argv[4]).resolve() if resume else original/'Nexora.exe'
    database = original / 'nexora-data' / 'ledger.sqlite3'
    with closing(sqlite3.connect(database.as_uri()+'?mode=ro',uri=True)) as source:
        profile = source.execute('SELECT endpoint,nickname,server,owner FROM cloud_identity').fetchone()
        assert profile and profile[:3] == (endpoint,'NEXORA_QA_RC10','Phoenix') and profile[3]
        token = source.execute("SELECT value FROM local_settings WHERE key='google_drive_refresh' AND value<>''").fetchone()
        assert token, 'QA Google OAuth is not connected'
        if not resume:output.mkdir(parents=True,exist_ok=False)
        for phase in (() if resume else ('source','receiver')):
            folder=output/phase
            (folder/'nexora-data').mkdir(parents=True)
            shutil.copy2(executable,folder/'Nexora.exe')
            with closing(sqlite3.connect(folder/'nexora-data'/'ledger.sqlite3')) as copy,copy:
                source.backup(copy)
                if phase=='receiver':
                    copy.execute("INSERT OR REPLACE INTO local_settings(key,value) VALUES('cloud_disabled','1')")
                assert copy.execute('PRAGMA integrity_check').fetchone()==('ok',)
    results={'source':json.loads((output/'source.json').read_text(encoding='utf-8'))} if resume else {}
    with Desktop() as desktop:
        for phase in (('receiver','restore','ai') if resume else ('source','receiver','restore','ai')):
            folder=output/('source' if phase=='ai' else phase)
            if phase=='restore':
                folder.mkdir()
                shutil.copy2(executable,folder/'Nexora.exe')
                run_app(desktop,folder/'Nexora.exe',environment={
                    'LOCALAPPDATA':str(folder/'appdata'),'WEBVIEW2_USER_DATA_FOLDER':str(folder/'webview'),
                    'HTTPS_PROXY':'http://127.0.0.1:1','ALL_PROXY':'http://127.0.0.1:1'},measure=False)
                with closing(sqlite3.connect(folder/'nexora-data'/'ledger.sqlite3')) as copy,copy:
                    assert copy.execute('SELECT COUNT(*) FROM cloud_identity').fetchone()==(0,)
                    copy.executemany('INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)',[
                        ('ui_locale','ru'),('cloud_endpoint_override',endpoint),('google_drive_refresh',token[0]),
                        ('updates_start','0'),('updates_background','0'),('game_hotkey',''),('close_to_tray','0')])
            elif resume:shutil.copy2(executable,folder/'Nexora.exe')
            with socket.socket() as listener:
                listener.bind(('127.0.0.1',0));port=listener.getsockname()[1]
            environment={'LOCALAPPDATA':str(folder/'appdata'),'WEBVIEW2_USER_DATA_FOLDER':str(folder/'webview'),
                         'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS':f'--remote-debugging-port={port}'}
            with desktop.start(folder/'Nexora.exe',environment=environment):
                wait_until(lambda:check_cdp(port),30,'WebView2 CDP unavailable')
                report=output/(phase+'.json')
                result=subprocess.run(['node',str(Path(__file__).with_suffix('.mjs')),str(port),phase,str(report)],
                    capture_output=True,encoding='utf-8',errors='replace',timeout=420,creationflags=subprocess.CREATE_NO_WINDOW)
                print(result.stdout,flush=True)
                if result.returncode:raise RuntimeError(result.stderr)
                results[phase]=json.loads(report.read_text(encoding='utf-8'))
            with closing(sqlite3.connect(folder/'nexora-data'/'ledger.sqlite3')) as copy:
                assert copy.execute('SELECT endpoint,nickname,server,owner FROM cloud_identity').fetchone()==profile
                assert copy.execute('PRAGMA integrity_check').fetchone()==('ok',)
    assert results['source']['final']==results['receiver']['after']==results['restore']['capital']
    (output/'result.json').write_text(json.dumps({'profile':profile[1],'owner':profile[3],
        'directDrive':True,'profileRestored':True,'cloudAi':True},indent=2),encoding='utf-8')


if __name__=='__main__':
    main()
