"""Exercise the actual signed client's runtime and model wizard on hosted Windows."""
import json
import hashlib
import os
from pathlib import Path
import shutil
import sqlite3
import socket
import subprocess
import sys
from contextlib import closing

from live_update_windows import RunnerDesktop, wait_until, check_cdp
from smoke_windows import run_app, seed_upgrade_state, check, post_message


def main():
    assert os.environ.get('GITHUB_ACTIONS') == 'true'
    candidate, output = map(lambda value: Path(value).resolve(), sys.argv[1:])
    output.mkdir(parents=True, exist_ok=False)
    installation = output / 'installation'
    installation.mkdir()
    for name in ('Nexora.exe', 'update.exe', 'update-recovery.exe'):
        shutil.copy2(candidate / name, installation / name)
    executable = installation / 'Nexora.exe'
    local = output / 'appdata'
    models = output / 'models'
    local.mkdir(); models.mkdir()
    environment = {'LOCALAPPDATA': str(local), 'OLLAMA_MODELS': str(models),
                   'WEBVIEW2_USER_DATA_FOLDER': str(output / 'webview')}
    evaluate=os.environ.get('EVALUATE_ASSISTANT')=='true'
    simulate_game=os.environ.get('NEXORA_QA_GAME')=='true'
    model=os.environ.get('NEXORA_QA_MODEL') or 'qwen2.5:1.5b'
    assert model in ('qwen2.5:1.5b','qwen2.5:3b'),model
    model_name,model_tag=model.split(':')
    voice_result=None
    if evaluate:
        # Setup is exercised only on the disposable hosted Windows machine.
        setup_root=output/'setup-installation'
        subprocess.run([str(candidate/'Nexora-Setup.exe'),'/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/SP-',f'/DIR={setup_root}','/TASKS='],check=True,timeout=240,creationflags=subprocess.CREATE_NO_WINDOW)
        voice=setup_root/'voice'/'b5907'
        assert hashlib.sha256((voice/'model.bin').read_bytes()).hexdigest()=='422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898'
        # Synthetic Windows SAPI speech fixture, 16 kHz mono PCM, no user recording.
        converted=Path(__file__).with_name('assistant_voice_qa.wav')
        transcript=output/'voice-transcript'
        subprocess.run([str(voice/'Release'/'whisper-cli.exe'),'-m',str(voice/'model.bin'),'-f',str(converted),'-l','en','-t','2','-ng','-nt','-np','-otxt','-of',str(transcript)],check=True,timeout=90,creationflags=subprocess.CREATE_NO_WINDOW)
        voice_result=transcript.with_suffix('.txt').read_text(encoding='utf-8').strip()
        assert 'park' in voice_result.lower() and 'vehicle' in voice_result.lower(),voice_result
        (output/'result.json').write_text(json.dumps({'setupVoiceTranscription':voice_result},indent=2),encoding='utf-8')
    if evaluate:
        with socket.socket() as listener:
            listener.bind(('127.0.0.1',0));port=listener.getsockname()[1]
        environment['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS']=f'--remote-debugging-port={port}'
    with RunnerDesktop() as desktop:
        run_app(desktop, executable, environment={**environment, 'HTTPS_PROXY': 'http://127.0.0.1:1'}, measure=False)
        db = installation / 'nexora-data' / 'ledger.sqlite3'
        seed_upgrade_state(db)
        with closing(sqlite3.connect(db)) as conn, conn:
            conn.executemany('INSERT OR REPLACE INTO local_settings(key,value) VALUES(?,?)', [
                ('ui_locale','ru'), ('cloud_disabled','1'), ('cloud_prompt_dismissed','1'),
                ('updates_start','0'), ('updates_background','0'), ('ai_compute','cpu'),
                ('ai_local_model',model), ('game_processes','Nexora.exe' if simulate_game else 'nexora-qa-never-game.exe'),
                ('ai_game_policy','allow' if simulate_game else 'pause'), ('active_server','Phoenix')])
        with desktop.start(executable, environment=environment) as app:
            hwnd = wait_until(lambda: app.windows().get('NEXORA'), 30, 'NEXORA window unavailable')
            runtime = local / 'Nexora' / 'ai-runtime' / '0.40.22' / 'ollama.exe'
            manifest = models / 'manifests' / 'registry.ollama.ai' / 'library' / model_name / model_tag
            use_cdp=False
            if evaluate:
                try:
                    wait_until(lambda: check_cdp(port),15,'Hosted WebView2 CDP unavailable')
                    use_cdp=True
                except TimeoutError:
                    pass
            if use_cdp:
                wizard=['node',str(Path(__file__).with_name('runtime_install_qa_cdp.mjs')),str(port)]
            else:
                wizard=['pwsh','-NoProfile','-NonInteractive','-File',str(Path(__file__).with_name('runtime_install_qa.ps1')),
                        '-Handle',str(hwnd),'-RuntimePath',str(runtime),'-ManifestPath',str(manifest)]
            result = subprocess.run(wizard,
                                    capture_output=True, encoding='utf-8', errors='replace', timeout=1100, creationflags=subprocess.CREATE_NO_WINDOW)
            (output / 'wizard.log').write_text(result.stdout + result.stderr, encoding='utf-8')
            if result.returncode:
                raise RuntimeError(result.stdout + result.stderr)
            assert runtime.is_file() and manifest.is_file()
            summary={'runtimeInstalled':True,'model':model,'modelInstalled':True,'cpuModelTest':True,'simulatedGame':simulate_game,'setupVoiceTranscription':voice_result,'evaluationComplete':False}
            (output/'result.json').write_text(json.dumps(summary,indent=2),encoding='utf-8')
            if evaluate:
                result_file=output/'assistant-quality.json'
                if use_cdp:
                    evaluation=['node',str(Path(__file__).with_name('assistant_eval_cdp.mjs')),str(port),str(result_file),model]
                else:
                    evaluation=['pwsh','-NoProfile','-NonInteractive','-File',str(Path(__file__).with_name('assistant_eval_uia.ps1')),'-Handle',str(hwnd),'-Output',str(result_file),'-ManifestPath',str(manifest)]
                result=subprocess.run(evaluation,capture_output=True,encoding='utf-8',errors='replace',timeout=2200,creationflags=subprocess.CREATE_NO_WINDOW)
                print(result.stdout,flush=True)
                if result_file.exists():
                    summary['evaluationComplete']=len(json.loads(result_file.read_text(encoding='utf-8-sig')))==50
                summary['modelLifecycleComplete']=result.returncode==0 and manifest.is_file()
                (output/'result.json').write_text(json.dumps(summary,indent=2),encoding='utf-8')
                if result.returncode:raise RuntimeError(result.stderr)
                assert len(json.loads(result_file.read_text(encoding='utf-8-sig')))==50 and manifest.is_file()
                summary['evaluationComplete']=True
            (output/'result.json').write_text(json.dumps(summary,indent=2),encoding='utf-8')
            with closing(sqlite3.connect(db)) as conn, conn:
                conn.execute("INSERT OR REPLACE INTO local_settings(key,value) VALUES('close_to_tray','0')")
            check(post_message(hwnd,0x0010,0,0))
            app.wait(15000)
            print(result.stdout.strip(),flush=True)


if __name__ == '__main__':
    main()
