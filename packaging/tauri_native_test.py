from pathlib import Path
from contextlib import closing
import ctypes as c, importlib.util, json, os, shutil, socket, sqlite3, subprocess, sys, tempfile, time, urllib.request, uuid
sys.stdout.reconfigure(encoding='utf-8')
root=Path(__file__).resolve().parent.parent
spec=importlib.util.spec_from_file_location('win_smoke',root/'packaging/smoke_windows.py')
smoke=importlib.util.module_from_spec(spec);spec.loader.exec_module(smoke)
exe_source=Path(sys.argv[1] if len(sys.argv)>1 else root/'dist/Nexora.exe').resolve()
output=Path(os.environ.get('NEXORA_CAPTURE_DIR',root/'target/tauri-native-shots')).resolve()
output.mkdir(parents=True,exist_ok=True)
scratch=root/'target'
scratch.mkdir(exist_ok=True)
with smoke.Desktop() as desktop, tempfile.TemporaryDirectory(prefix='nexora-tauri-',dir=scratch,ignore_cleanup_errors=True) as temp:
    for mode in (sys.argv[2:] or ['fresh','upgrade','offline','modes','modes-reopen']):
        work=Path(temp)/({'modes-reopen':'modes','premium-reopen':'premium'}.get(mode,mode))
        if mode not in ('modes-reopen','premium-reopen'):
            work.mkdir()
        exe=Path(shutil.copy2(exe_source,work/'Nexora.exe'))
        for name in ('update.exe','update-recovery.exe'):
            component=exe_source.with_name(name)
            if component.exists(): shutil.copy2(component,work/name)
        if mode.startswith('updater'):
            exe=work/'update.exe'
            if mode!='updater':
                db=work/'nexora-data'/'ledger.sqlite3';db.parent.mkdir()
                with closing(sqlite3.connect(db)) as conn,conn:
                    conn.execute('CREATE TABLE local_settings(key TEXT PRIMARY KEY,value TEXT)')
                    conn.execute('INSERT INTO local_settings VALUES(?,?)',('ui_locale',mode.split('-',1)[1]))
        if mode=='upgrade':
            db=work/'nexora-data'/'ledger.sqlite3';db.parent.mkdir()
            identifier=str(uuid.uuid4())
            with closing(sqlite3.connect(db)) as conn,conn:
                for name in ['schema.sql',*(f'schema_v{i}.sql' for i in range(2,20))]:
                    conn.executescript((root/'src'/name).read_text(encoding='utf-8'))
                conn.executemany("INSERT INTO local_settings(key,value) VALUES(?,?)",[
                    ('active_server','Phoenix'),('profile_nickname','Upgrade QA'),('ui_advanced','1'),('game_hotkey','')])
                conn.execute("INSERT INTO accounts(id,server,name,available,balance) VALUES(?,'Phoenix','Банк',1,500)",(identifier,))
                conn.execute("INSERT INTO entries(id,server,kind,amount,credit,date,category,comment) VALUES(?,'Phoenix',1,500,?,1,'','')",(str(uuid.uuid4()),identifier))
        with socket.socket() as listener:
            listener.bind(('127.0.0.1',0));port=listener.getsockname()[1]
        environment={'WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS':f'--remote-debugging-port={port}',
                     'WEBVIEW2_USER_DATA_FOLDER':str(work/'webview'), 'LOCALAPPDATA':str(work/'appdata'),
                     'HTTPS_PROXY':'http://127.0.0.1:1', 'ALL_PROXY':'http://127.0.0.1:1',
                     'NO_PROXY':'localhost,127.0.0.1'}
        if mode in ('service-live','supporters-live'):
            environment.pop('HTTPS_PROXY');environment.pop('ALL_PROXY');environment.pop('NO_PROXY')
        if mode in ('ai-quality','model-delete','ai-calibration'):
            runtime=root/'target'/'ollama-qa-0.40.22'
            managed=work/'appdata'/'Nexora'/'ai-runtime'/'0.40.22'
            managed.mkdir(parents=True)
            os.link(runtime/'ollama.exe',managed/'ollama.exe')
            shutil.copytree(runtime/'lib',managed/'lib',copy_function=os.link)
            models=work/'models'
            shutil.copytree(runtime/'models',models,copy_function=os.link)
            environment['OLLAMA_MODELS']=str(models)
            if mode=='model-delete':
                manifest=models/'manifests'/'registry.ollama.ai'/'library'/'qwen2.5'
                shutil.copy2(manifest/'1.5b',manifest/'3b')
        if mode=='voice-bundle':
            shutil.copytree(root/'target'/'voice-bundle-b5907',work/'voice'/'b5907',copy_function=os.link)
        with desktop.start(exe,environment=environment) as process:
            url=f'http://127.0.0.1:{port}/json/version'
            deadline=time.monotonic()+20
            while time.monotonic()<deadline:
                try:
                    with urllib.request.urlopen(url,timeout=1) as response: json.load(response)
                    break
                except OSError: time.sleep(.15)
            else: raise RuntimeError(f'WebView2 debugging port unavailable; windows={list(process.windows())}')
            database=work/'nexora-data'/'ledger.sqlite3'
            check=subprocess.run(['node',str(root/'packaging/tauri_native_test.mjs'),str(port),mode,str(output),str(database),str(process.pid)],
                                 capture_output=True,text=True,timeout=2400 if mode=='ai-quality' else 480 if mode=='ai-calibration' else 240,encoding='utf-8',creationflags=subprocess.CREATE_NO_WINDOW)
            print(check.stdout,flush=True,end='')
            if check.returncode!=0: raise RuntimeError(check.stderr)
            windows=process.windows()
            if mode=='appearance':
                smoke.assert_main_rounded(windows['NEXORA'])
                smoke.verify_backdrops(desktop,windows['NEXORA'])
            if mode=='auxiliary':
                for title in ('NEXORA · Баланс','NEXORA · Быстрое меню'):
                    smoke.assert_auxiliary(windows[title])
                assert not smoke.window_style(windows['NEXORA · Баланс'],-16)&0x00040000, 'Widget retains a manual resize frame'
                smoke.verify_backdrops(desktop,windows['NEXORA · Быстрое меню'])
                smoke.check(smoke.post_message(windows['NEXORA · Быстрое меню'],0x0010,0,0))
                deadline=time.monotonic()+4
                while 'NEXORA · Быстрое меню' in process.windows() and time.monotonic()<deadline:
                    time.sleep(.05)
                smoke.verify_backdrops(desktop,windows['NEXORA · Баланс'])
            if mode.startswith('updater'):
                smoke.assert_auxiliary(windows['NEXORA Updater'])
                smoke.verify_backdrops(desktop,windows['NEXORA Updater'])
                smoke.check(smoke.post_message(windows['NEXORA Updater'],0x0010,0,0))
                process.wait(8000)
                continue
            if 'NEXORA' in windows:
                if database.exists():
                    with closing(sqlite3.connect(database)) as conn,conn:
                        conn.execute("INSERT OR REPLACE INTO local_settings(key,value) VALUES('close_to_tray','0')")
                smoke.check(smoke.post_message(windows['NEXORA'],0x0010,0,0))
                process.wait(8000)
            time.sleep(0.8)
        db=work/'nexora-data'/'ledger.sqlite3'
        with closing(sqlite3.connect(db)) as conn:
            assert conn.execute('PRAGMA user_version').fetchone()==(21,)
            assert conn.execute('PRAGMA integrity_check').fetchone()==('ok',)
            if mode=='upgrade':
                assert conn.execute('SELECT balance FROM accounts WHERE id=?',(identifier,)).fetchone()==(500,)
                assert conn.execute("SELECT value FROM local_settings WHERE key='ui_advanced'").fetchone()==('1',)
            elif mode=='offline':
                assert conn.execute("SELECT COUNT(*) FROM cloud_identity").fetchone()==(0,)
                assert conn.execute("SELECT amount FROM entries WHERE kind=2").fetchone()==(500,)
                assert conn.execute("SELECT COUNT(*) FROM sync_queue").fetchone()[0]>0
            elif mode=='appearance':
                settings=dict(conn.execute('SELECT key,value FROM local_settings'))
                assert settings['profile_nickname']=='NEXORA_QA_Renamed'
                assert settings['ui_theme']=='ocean' and settings['ui_background']=='solid' and settings['ui_window_opacity']=='100'
                assert settings['ui_glass_blur']=='80' and settings['ui_glass_adaptive']=='1'
                assert not json.loads(settings['widgets_layout'])[0]['enabled']
            else:
                assert conn.execute("SELECT value FROM local_settings WHERE key='cloud_disabled'").fetchone()==('1',)
                assert conn.execute('SELECT COUNT(*) FROM cloud_identity').fetchone()==(0,)
