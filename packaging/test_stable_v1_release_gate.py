"""Offline v1-only guard tests. No real marker, signing, GitHub or production mutation."""
import copy
import datetime as dt
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import stable_release_gate as old_gate
import stable_release_v1_gate as gate
import verify_v1_package as package

NOW=dt.datetime(2026,12,25,tzinfo=dt.timezone.utc)
SOURCE='a'*40
MAIN='b'*40
DIGEST='c'*64


def review_marker():
    review=dict.fromkeys(gate.REVIEW_FLAGS,True)
    review.update(source_sha=SOURCE,target_tag=gate.TAG,reviewed_at=NOW.isoformat().replace('+00:00','Z'),
                  google_report_sha256='1'*64,migration_report_sha256='2'*64,
                  windows_report_sha256='3'*64,production_endpoint_sha256='4'*64)
    return {'schema':gate.SCHEMA,'target':gate.TARGET,'version':gate.VERSION,'approval':gate.PREPARE_APPROVAL,
            'integration_run_id':12,'integration_run_attempt':1,'integration_source_sha':SOURCE,
            'expected_stable':{'tag':gate.OLD_TAG,'release_id':gate.OLD_RELEASE_ID,'ref_sha':gate.OLD_REF_SHA,
                               'ref_type':gate.OLD_REF_TYPE,'fingerprint':'5'*64},'production_review':review}


def package_report():
    assets={name:{'sha256':str(i+1)*64,'size':10+i} for i,name in enumerate(package.NAMES)}
    assets['update-recovery.exe']=copy.deepcopy(assets['update.exe'])
    return {'schema':gate.SCHEMA,'target':gate.TARGET,'version':gate.VERSION,'source_sha':SOURCE,'host':'github-hosted-windows',
            'files':assets,**dict.fromkeys(('application_resource','installer_resource','updater_status','recovery_status'),gate.VERSION)}


def context(workflow,event):
    return {'GITHUB_ACTIONS':'true','RUNNER_ENVIRONMENT':'github-hosted','GITHUB_REPOSITORY':gate.REPO,
            'GITHUB_REF':'refs/heads/main','GITHUB_SHA':MAIN,'GITHUB_EVENT_NAME':event,
            'GITHUB_WORKFLOW_REF':f'{gate.REPO}/.github/workflows/{workflow}@refs/heads/main','GITHUB_WORKFLOW_SHA':MAIN}


class V1GateTest(unittest.TestCase):
    def test_exact_target_schema_and_old_marker_refused(self):
        value=review_marker()
        self.assertEqual(gate.validate_marker(value,NOW),value)
        self.assertEqual(old_gate.VERSION,'0.6.0')
        self.assertEqual(old_gate.MARKER,Path('packaging/stable-release-request.json'))
        self.assertNotEqual(old_gate.MARKER,gate.MARKER)
        self.assertNotEqual(old_gate.QA,gate.QA)
        self.assertNotEqual(old_gate.RELEASE,gate.RELEASE)
        self.assertNotEqual(old_gate.PUBLISH,gate.PUBLISH)
        for invalid in ({'version':v} for v in ('0.6.0','1.0','1.0.0-rc.1','1.0.1','v1.0.0','1.0.0+build')):
            with self.subTest(invalid=invalid),self.assertRaises(RuntimeError):gate.validate_marker(dict(value,**invalid),NOW)
        for invalid in ({'schema':1},{'schema':True},{'target':'nexora-stable-v0.6.0'},
                        {'approval':'PUBLISH v0.6.0'},{'approval':'PUBLISH v1.0.0'},
                        {'integration_run_id':True},{'integration_source_sha':'x'*40}):
            with self.subTest(invalid=invalid),self.assertRaises(RuntimeError):gate.validate_marker(dict(value,**invalid),NOW)
        legacy={k:v for k,v in value.items() if k!='target'};legacy.update(schema=1,version='0.6.0',approval='PUBLISH v0.6.0')
        with self.assertRaises(RuntimeError):gate.validate_marker(legacy,NOW)
        with self.assertRaises(RuntimeError):old_gate.validate_marker(value,NOW)
        for key,bad in (('target_tag','v0.6.0'),('source_sha','d'*40),('windows_workstation_visual_review',False),('windows_setup_portable_review',False),
                        ('windows_report_sha256','0'*64),('reviewed_at','2000-01-01T00:00:00Z')):
            wrong=copy.deepcopy(value);wrong['production_review'][key]=bad
            with self.assertRaises(RuntimeError):gate.validate_marker(wrong,NOW)
        for field,bad in (('tag','v0.6.0'),('release_id',999),('ref_sha','d'*40),('ref_type','commit'),('fingerprint','0'*64)):
            wrong=copy.deepcopy(value);wrong['expected_stable'][field]=bad
            with self.assertRaises(RuntimeError):gate.validate_marker(wrong,NOW)

    def test_workflow_context_pins_literal_v1_identity(self):
        for wf,event in ((gate.CONTROLLER,'push'),(gate.RELEASE,'workflow_dispatch'),(gate.PUBLISH,'workflow_dispatch')):
            with patch.dict(os.environ,context(wf,event),clear=True):gate.workflow_context(wf,event)
            for k,v in (('GITHUB_WORKFLOW_REF',f'{gate.REPO}/.github/workflows/{old_gate.RELEASE}@refs/heads/main'),
                        ('GITHUB_WORKFLOW_SHA',SOURCE),('RUNNER_ENVIRONMENT','self-hosted'),('GITHUB_ACTIONS','false'),
                        ('GITHUB_REF','refs/heads/preview/stable-1.0.0'),('GITHUB_EVENT_NAME','pull_request')):
                with patch.dict(os.environ,{**context(wf,event),k:v},clear=True),self.assertRaises(RuntimeError):gate.workflow_context(wf,event)

    def test_controller_only_prepares_and_never_dispatches_publisher(self):
        marker=review_marker();run={'id':42,'run_attempt':1}
        with patch.object(gate,'workflow_context'),patch.object(gate,'preflight',return_value=(marker,MAIN,DIGEST)), \
                patch.object(gate,'dispatch',return_value=42) as dispatch,patch.object(gate,'wait_success',return_value=run), \
                patch.object(gate,'verify_candidate',return_value=(run,{})),patch.object(gate,'absent_target'), \
                patch.object(gate,'api') as api,patch.object(gate,'summary') as summary:
            gate.controller()
            dispatch.assert_called_once_with(gate.RELEASE,{'stable_marker_sha':DIGEST},marker,MAIN)
            api.assert_not_called()
            self.assertIn('No tag or release created',summary.call_args.args[0])

    def test_wrong_final_approval_never_reads_or_mutates_remote(self):
        for approval in ('PREPARE v1.0.0','PUBLISH v0.6.0','PUBLISH v1.0','PUBLISH v1.0.1','PUBLISH v1.0.0-rc.1'):
            with patch.object(gate,'preflight') as pre,patch.object(gate,'api') as api:
                with self.assertRaises(RuntimeError):gate.prepare_publish(DIGEST,MAIN,42,approval,'missing')
                with self.assertRaises(RuntimeError):gate.publish(DIGEST,MAIN,42,approval,'missing','missing','missing')
                pre.assert_not_called();api.assert_not_called()

    def test_prior_stable_and_superseded_060_stop(self):
        release={'id':gate.OLD_RELEASE_ID,'tag_name':gate.OLD_TAG,'draft':False,'prerelease':False,'assets':[]}
        ref={'object':{'type':gate.OLD_REF_TYPE,'sha':gate.OLD_REF_SHA}}
        with patch.object(gate,'api',side_effect=[release,ref]):snapshot=gate.stable_snapshot()
        self.assertEqual(snapshot['ref_sha'],gate.OLD_REF_SHA)
        for changed in (dict(release,tag_name='v0.6.0'),dict(release,id=999),dict(release,prerelease=True)):
            with patch.object(gate,'api',side_effect=[changed,ref]),self.assertRaises(RuntimeError):gate.stable_snapshot()
        with patch.object(gate,'api',side_effect=[release,{'object':{'type':'commit','sha':SOURCE}}]),self.assertRaises(RuntimeError):gate.stable_snapshot()
        marker=review_marker()
        marker['expected_stable']=snapshot
        def read(path,query=None,absent=False):
            if path=='/git/ref/heads/main':return {'object':{'type':'commit','sha':MAIN}}
            if path=='/releases':return []
            if path.startswith('/git/ref/tags/') or path.startswith('/releases/tags/'):return None
            self.fail(path)
        with patch.object(gate,'api',side_effect=read),patch.object(gate,'stable_snapshot',return_value=snapshot):gate.absent_target(marker,MAIN)
        for conflict in ('/git/ref/tags/v0.6.0','/releases/tags/v0.6.0','/git/ref/tags/v1.0.0','/releases/tags/v1.0.0','/releases'):
            def modified(path,query=None,absent=False):
                if path==conflict:return [{'tag_name':'v0.6.0'}] if path=='/releases' else {'existing':True}
                return read(path,query,absent)
            with patch.object(gate,'api',side_effect=modified),patch.object(gate,'stable_snapshot',return_value=snapshot),self.assertRaises(RuntimeError):gate.absent_target(marker,MAIN)

    def test_all_manifest_and_lock_roots_pinned(self):
        self.assertEqual(gate.validate_versions(),gate.VERSION)
        sources=('Cargo.toml','Cargo.lock','ui/package.json','ui/package-lock.json','tauri.conf.json','CHANGELOG.md')
        with tempfile.TemporaryDirectory() as folder:
            root=Path(folder)
            for name in sources:
                (root/name).parent.mkdir(parents=True,exist_ok=True);shutil.copy2(gate.ROOT/name,root/name)
            for name in sources:
                p=root/name;original=p.read_text(encoding='utf-8')
                if name=='Cargo.lock':bad=original.replace('name = "nexora"\nversion = "1.0.0"','name = "nexora"\nversion = "0.6.0"',1)
                elif name=='ui/package-lock.json':
                    data=json.loads(original);data['packages']['']['version']='0.6.0';bad=json.dumps(data)
                elif name=='CHANGELOG.md':bad=original.replace('## 1.0.0','## 1.0.0-rc.1',1)
                else:bad=original.replace('1.0.0','0.6.0',1)
                self.assertNotEqual(original,bad)
                p.write_text(bad,encoding='utf-8')
                with self.subTest(name=name),self.assertRaises(RuntimeError):gate.validate_versions(root)
                p.write_text(original,encoding='utf-8')
            (root/'packaging').mkdir();(root/old_gate.MARKER).write_text('{}')
            with self.assertRaises(RuntimeError):gate.validate_versions(root)

    def test_source_guard_only_exact_v1_marker_and_provenance(self):
        marker=review_marker()
        def git(*args,**_):
            if args[1]=='rev-list':return MAIN+' '+SOURCE
            if args[1]=='ls-tree':return ''
            if args[1]=='diff' and '--name-status' in args:return 'A\0'+gate.MARKER.as_posix()+'\0'
            return ''
        with patch.object(gate,'command',side_effect=git),patch.object(gate,'validate_versions',return_value='1.0.0') as validate:
            gate.source_guard(marker,MAIN);validate.assert_called_once()
        for path in (old_gate.MARKER.as_posix(), 'ui/package.json', '.github/workflows/release-v1.yml'):
            def wrong(*args,**kw):
                if args[1]=='diff' and '--name-status' in args:return 'A\0'+path+'\0'
                return git(*args,**kw)
            with patch.object(gate,'command',side_effect=wrong),self.assertRaises(RuntimeError):gate.source_guard(marker,MAIN)
        def changed(*args,**kw):
            if args[1]=='ls-tree':return 'previous marker'
            return git(*args,**kw)
        with patch.object(gate,'command',side_effect=changed),self.assertRaises(RuntimeError):gate.source_guard(marker,MAIN)
        run={'path':'.github/workflows/'+gate.QA,'head_branch':gate.QA_BRANCH,'head_sha':SOURCE,'event':'push',
             'repository':{'full_name':gate.REPO},'head_repository':{'full_name':gate.REPO},'id':12,'run_attempt':1}
        gate.checked_run(run,gate.QA,gate.QA_BRANCH,SOURCE,{'push'})
        for wrong in (dict(run,path='.github/workflows/'+old_gate.QA),dict(run,head_branch=old_gate.QA_BRANCH),dict(run,head_sha=MAIN)):
            with self.assertRaises(RuntimeError):gate.checked_run(wrong,gate.QA,gate.QA_BRANCH,SOURCE,{'push'})

    def test_packaged_version_and_exact_signed_binary_contract(self):
        self.assertEqual(package.verify_status({'status':'ready','current_version':'1.0.0','history':[],'last_check':None}),'1.0.0')
        for status in ({'current_version':'0.6.0'}, {'current_version':'1.0.0-rc.1'}, {'status':'error'}, {'history':[{}]}, {'last_check':{}}):
            with self.assertRaises(RuntimeError):package.verify_status(dict(status='ready',current_version='1.0.0',history=[],last_check=None)|status)
        report=package_report();assets=report['files']
        gate.validate_package_report(report,SOURCE,assets['Nexora.exe']['sha256'],assets)
        for key,bad in (('schema',1),('target','old'),('version','0.6.0'),('source_sha',MAIN),('host','untrusted'),('updater_status','0.6.0'),('installer_resource','1.0.1')):
            with self.assertRaises(RuntimeError):gate.validate_package_report(dict(report,**{key:bad}),SOURCE)
        for name,key,bad in (('Nexora.exe','size',120000001),('update.exe','sha256','e'*64),('update-recovery.exe','size',1)):
            wrong=copy.deepcopy(report);wrong['files'][name][key]=bad
            with self.assertRaises(RuntimeError):gate.validate_package_report(wrong,SOURCE)
        with self.assertRaises(RuntimeError):gate.validate_package_report(report,SOURCE,'f'*64,assets)
        wrong=copy.deepcopy(assets);wrong['update.exe']['sha256']='a'*64
        with self.assertRaises(RuntimeError):gate.validate_package_report(report,SOURCE,assets['Nexora.exe']['sha256'],wrong)

    def test_signed_proof_binds_package_and_distinct_target(self):
        marker=review_marker();run={'id':42,'run_attempt':3};pin={'tag':'p','sha256':'a'*64,'size_bytes':100,'source_commit':SOURCE}
        assets={name:{'sha256':'e'*64,'size':100} for name in gate.ASSETS}
        proof={'schema':2,'target':gate.TARGET,'version':'1.0.0','source_sha':MAIN,'run_id':42,'run_attempt':3,
               'marker_sha256':DIGEST,'integration_run_id':12,'native_report_sha256':'7'*64,'native_binary_sha256':'e'*64,
               'user_native_report_sha256':'8'*64,'package_report_sha256':'9'*64,
               'pin_sha256':gate.sha_bytes(gate.canonical(pin)),'assets':assets}
        with patch.object(gate,'file_json',return_value=pin):
            args=(run,marker,MAIN,DIGEST,'7'*64,'8'*64,'9'*64)
            self.assertEqual(gate.validate_evidence(proof,*args),assets)
            for wrong in (dict(proof,schema=1),dict(proof,target='old'),dict(proof,version='0.6.0'),
                          dict(proof,package_report_sha256='a'*64),dict(proof,run_attempt=1)):
                with self.assertRaises(RuntimeError):gate.validate_evidence(wrong,*args)
            without=copy.deepcopy(proof);del without['package_report_sha256']
            with self.assertRaises(RuntimeError):gate.validate_evidence(without,*args)

    def test_frozen_rc13_proof_requires_exact_1_0_and_unchanged_candidate_files(self):
        with tempfile.TemporaryDirectory() as folder:
            root=Path(folder)
            for name in ('Nexora.exe','update.exe','update-manifest.json'):(root/name).write_bytes(name.encode())
            value={'status':'verified','version':'1.0.0','old_version':'0.6.0-rc.13',
                   'old_tag_sha':'cf810de4ae5108a7288396476a0f456b3e7f781e',
                   'old_updater_sha256':'107a3a2f7c6e96c1e7b0df02ccc69544aaba93615200436effd533a1ec30edf1',
                   'key_id':'33b352b0c266a14a5beb08093937f6f06f772e7cccff01ca12a163ffad803b86',
                   'candidate_manifest_sha256':gate.sha_file(root/'update-manifest.json'),'max_file_bytes':120000000,
                   'candidate_files':[{'path':name,'size':(root/name).stat().st_size,'sha256':gate.sha_file(root/name)} for name in ('Nexora.exe','update.exe')]}
            path=root/'report.json';path.write_text(json.dumps(value))
            gate.rc13_proof(path,root)
            for key,bad in (('version','0.6.0'),('version','1.0.0-rc.1'),('max_file_bytes',120000001),('candidate_files',[])):
                path.write_text(json.dumps(dict(value,**{key:bad})))
                with self.assertRaises(RuntimeError):gate.rc13_proof(path,root)
            path.write_text(json.dumps(value));(root/'Nexora.exe').write_bytes(b'changed')
            with self.assertRaises(RuntimeError):gate.rc13_proof(path,root)

    def test_workflows_are_separate(self):
        wf=gate.ROOT/'.github/workflows'
        controller=(wf/gate.CONTROLLER).read_text(encoding='utf-8')
        build=(wf/gate.RELEASE).read_text(encoding='utf-8');publisher=(wf/gate.PUBLISH).read_text(encoding='utf-8')
        qa=(wf/gate.QA).read_text(encoding='utf-8')
        self.assertIn(gate.MARKER.as_posix(),controller);self.assertNotIn(old_gate.MARKER.as_posix(),controller)
        self.assertIn('contents: read',controller);self.assertNotIn('contents: write',controller)
        self.assertIn('contents: read',build);self.assertNotIn('contents: write',build)
        self.assertIn('signed-stable-v1-candidate',build);self.assertNotIn('signed-release-candidate',build)
        self.assertIn('contents: write',publisher);self.assertIn('PUBLISH v1.0.0',publisher)
        self.assertIn('verify-rc13-compat.mjs candidate 1.0.0',publisher)
        self.assertIn('verify-stable-upgrade.mjs candidate 1.0.0',publisher)
        self.assertIn('preview/stable-1.0.0',qa);self.assertNotIn('preview/stable-0.6.0',qa)
        self.assertIn('contents: read',qa);self.assertNotIn('NEXORA_UPDATE_SIGNING_KEY: ${{ secrets.',qa)


if __name__=='__main__':unittest.main()
