"""Offline fixture/proof/CLI tests. Native Win32 rehearsal remains a hosted gate."""
import contextlib
import copy
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import stable_release_gate as gate
import stable_upgrade_rehearsal as rehearsal


class RehearsalTest(unittest.TestCase):
    def test_historical_fixture_data_and_schema(self):
        # Compare exact current immutable migration files with historical trees
        # separately; here exercise the same SQL and snapshot verifier offline.
        for version,pin in rehearsal.pins().items():
            with self.subTest(version=version), tempfile.TemporaryDirectory() as folder:
                path=Path(folder)/'profile'/'ledger.sqlite3'
                rehearsal.seed_database(path,pin,lambda _,name:(rehearsal.ROOT/'src'/name).read_text())
                rehearsal.verify_database(path,pin['schema'])
                with contextlib.closing(sqlite3.connect(path)) as db,db:
                    db.execute('UPDATE accounts SET balance=0')
                with self.assertRaises(RuntimeError):rehearsal.verify_database(path,pin['schema'])

    def test_exact_cli_exit_and_json_status_and_secret_exclusion(self):
        with tempfile.TemporaryDirectory() as folder,patch.dict(os.environ,{'GH_TOKEN':'fake','NEXORA_UPDATE_SIGNING_KEY':'fake','NEXORA_GOOGLE_DESKTOP_SECRET':'fake'}):
            env=rehearsal.safe_source_environment(Path(folder))
            self.assertNotIn('GH_TOKEN',env);self.assertNotIn('NEXORA_UPDATE_SIGNING_KEY',env);self.assertNotIn('NEXORA_GOOGLE_DESKTOP_SECRET',env)
            path=Path(folder)/'update-recovery.exe'
            with patch.object(rehearsal.subprocess,'run',return_value=subprocess.CompletedProcess([],0,'{"stage":"backup"}\n{"status":"success"}\n','')) as proc:
                self.assertEqual(rehearsal.command(path,env,'--apply','--no-restart',expected_status='success')['status'],'success')
                self.assertEqual(proc.call_args.args[0],[str(path),'--apply','--no-restart'])
                self.assertEqual(proc.call_args.kwargs['env'],env)
            for value in (subprocess.CompletedProcess([],1,'{"status":"success"}',''),subprocess.CompletedProcess([],0,'non-json',''),subprocess.CompletedProcess([],0,'{"status":"rolled_back"}','')):
                with patch.object(rehearsal.subprocess,'run',return_value=value),self.assertRaises(RuntimeError):
                    rehearsal.command(path,env,'--apply',expected_status='success')

    def test_complete_rehearsal_checks_disposable_copy_not_only_final_status(self):
        # Mock only native executable responses. Exercise actual copies,
        # SQLite snapshot, digest and proof checks in run_one.
        import shutil
        for mutate in (False, True):
            with self.subTest(tamper_changes_data=mutate), tempfile.TemporaryDirectory() as folder:
                base=Path(folder);prior=base/'prior';prior.mkdir();candidate=base/'candidate';candidate.mkdir()
                old='0.5.3';new='0.6.0';pin=copy.deepcopy(rehearsal.pins()[old]);pin['assets']={}
                for name in gate.ASSETS:
                    (candidate/name).write_bytes(('new-'+name).encode())
                # Recovery and updater have identical new bytes by release contract.
                shutil.copy2(candidate/'update.exe',candidate/'update-recovery.exe')
                for name in ('Nexora.exe','update.exe','update-recovery.exe','update-manifest.json','update-manifest.sig','SHA256SUMS.txt','SHA256SUMS.sig'):
                    path=prior/name;path.write_bytes(('old-'+name).encode())
                    pin['assets'][name]=[1,path.stat().st_size,rehearsal.digest(path)]
                source_sql=rehearsal.seed_database
                def create(path,oldpin):
                    return source_sql(path,oldpin,lambda _,name:(rehearsal.ROOT/'src'/name).read_text())
                def native(exe,env,*args,expected_status,expected_exit=0):
                    installation=exe.parent;db=installation/'nexora-data'/'ledger.sqlite3';control=installation/'.nexora-update'
                    if expected_status=='ready' and exe.name=='update-recovery.exe':return {'status':'ready','current_version':old}
                    if expected_status=='verified':return {'status':'verified','version':new}
                    if expected_status=='invalid_signature':
                        if mutate:
                            with contextlib.closing(sqlite3.connect(db)) as conn,conn:conn.execute('UPDATE accounts SET balance=0')
                        return {'status':'invalid_signature'}
                    if expected_status=='success':
                        for name in ('Nexora.exe','update.exe'):shutil.copy2(candidate/name,installation/name)
                        # SQLite backup works independently of original hash.
                        with contextlib.closing(sqlite3.connect(db)) as source,contextlib.closing(sqlite3.connect(control/'ledger-before-update.sqlite3')) as dest:source.backup(dest)
                        return {'status':'success','latest_version':new}
                    if expected_status=='ready' and exe.name=='update.exe':
                        shutil.copy2(candidate/'update.exe',installation/'update-recovery.exe')
                        return {'status':'ready','current_version':new,'history':[{'from':old,'to':new,'result':'updated'}]}
                    self.fail('Unexpected native call')
                with patch.object(rehearsal,'seed_database',side_effect=create),patch.object(rehearsal,'command',side_effect=native):
                    if mutate:
                        with self.assertRaisesRegex(RuntimeError,'Rejected package changed'):
                            rehearsal.run_one(prior,candidate,base/'test',old,pin,new,rehearsal.candidate_state(candidate))
                    else:
                        result=rehearsal.run_one(prior,candidate,base/'test',old,pin,new,rehearsal.candidate_state(candidate))
                        self.assertEqual(set(result['checks']),rehearsal.CHECKS)
                        self.assertTrue(all(result['checks'].values()))

    def test_exact_both_legacy_proofs_required_and_bound_to_candidate(self):
        with tempfile.TemporaryDirectory() as folder:
            root=Path(folder);candidate=root/'candidate';candidate.mkdir()
            for name in gate.ASSETS:(candidate/name).write_bytes(name.encode())
            pinmap=rehearsal.pins();source='a'*40
            proof={'schema':1,'source_sha':source,'version':gate.VERSION,'candidate':rehearsal.candidate_state(candidate),
                   'prior_pins_sha256':rehearsal.digest(rehearsal.PINS_FILE),'host':'github-hosted-windows','status':'verified',
                   'legacy':{version:{'prior_source_sha':pin['source_sha'],'prior_app_sha256':pin['assets']['Nexora.exe'][2],
                                      'prior_recovery_sha256':pin['assets']['update-recovery.exe'][2],'input_schema':pin['schema'],
                                      'checks':dict.fromkeys(rehearsal.CHECKS,True)} for version,pin in pinmap.items()}}
            report=root/'proof.json'
            def validate(value):
                report.write_text(json.dumps(value),encoding='utf-8');gate.legacy_upgrade_proof(report,candidate,source)
            validate(proof)
            for mutate in (lambda x:x['legacy'].pop('0.5.3'), lambda x:x['legacy']['0.5.3']['checks'].update(dataUnchanged=False),
                           lambda x:x['legacy']['0.6.0-rc.13']['checks'].update(applied=1),
                           lambda x:x['legacy']['0.6.0-rc.13'].update(prior_recovery_sha256='a'*64),
                           lambda x:x.update(source_sha='b'*40),lambda x:x.update(prior_pins_sha256='0'*64)):
                changed=copy.deepcopy(proof);mutate(changed)
                with self.assertRaises(RuntimeError):validate(changed)
            (candidate/'Nexora.exe').write_text('tampered')
            with self.assertRaises(RuntimeError):validate(proof)


if __name__=='__main__':unittest.main()
