"""Offline tests for source-only inactive input fetch. No network or real token."""
import copy
import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import rc3_fetch_build_inputs as fetch

def sample():
    # Synthetic structure only, using exact reviewed identifiers and ordered
    # step names. For final integration use actual authenticated metadata too.
    s={"source_qa_sha":"595f272bbced8b30e4cf7046819112831e5b2815",
       "branch":"preview/vexora-vehicle-entitlement-qa",
       "workflow":".github/workflows/vexora-vehicle-entitlement-qa.yml",
       "job":"entitlement-candidate","run":51820613020,"attempt":1,
       "required_steps":[fetch.SOURCE_STEPS[2][1]],
       "bundle":{"id":17863560783,"name":"bundle","archive_bytes":20,"sha256":"a"*64},
       "proof":{"id":17863073713,"name":"proof","archive_bytes":30,"sha256":"b"*64}}
    pin={"source_built_sidecar":s,"repository_id":1493284579}
    run={"id":s["run"],"head_sha":s["source_qa_sha"],"head_branch":s["branch"],
         "path":s["workflow"],"event":"push","run_attempt":1,"conclusion":"success",
         "status":"completed","repository":{"id":1493284579},"head_repository":{"id":1493284579}}
    job={"id":160206445000,"run_id":s["run"],"head_sha":s["source_qa_sha"],
         "head_branch":s["branch"],"run_attempt":1,"status":"completed","conclusion":"success",
         "name":s["job"],"steps":[{"number":n,"name":v,"status":"completed","conclusion":"success"}
                                  for n,v in fetch.SOURCE_STEPS]}
    def artifact(label):
        a=s[label]
        return {"id":a["id"],"name":a["name"],"expired":False,"digest":"sha256:"+a["sha256"],
                "size_in_bytes":a["archive_bytes"],"workflow_run":{"id":s["run"],
                 "head_sha":s["source_qa_sha"],"head_branch":s["branch"],
                 "repository_id":1493284579,"head_repository_id":1493284579}}
    return pin,run,[job],artifact("bundle"),artifact("proof")

class SpyActions:
    # This spy isolates new checks; separately run with exact canonical old
    # helper on real pinned metadata and actual archive before review.
    def __init__(self):self.runs=0;self.artifacts=0
    def validate_run(self,*a,**kw):self.runs+=1
    def validate_artifact(self,*a,**kw):self.artifacts+=1

class Proc:
    def __init__(self, raw, code=0):
        self.stdout=io.BytesIO(raw);self.code=code;self.killed=False
    def __enter__(self):return self
    def __exit__(self,*exc):pass
    def wait(self,timeout):return self.code
    def poll(self):return self.code
    def kill(self):self.killed=True

class InputFetchTests(unittest.TestCase):
    def test_exact_source_metadata(self):
        a=SpyActions()
        fetch.validate_original_source_metadata(a,*sample())
        self.assertEqual((a.runs,a.artifacts),(1,2))

    def test_source_attempt_job_steps_archive_mutations(self):
        variants=[
            (1,"run_attempt",True),(1,"repository",{"id":123}),
            (1,"head_repository",{"id":123}),
            (3,"size_in_bytes",21),(4,"size_in_bytes",31),
            (3,"workflow_run",{"head_branch":"wrong"}),(4,"workflow_run",{}),
        ]
        for index,key,value in variants:
            rows=list(sample()); rows[index][key]=value
            with self.subTest(index=index,key=key), self.assertRaises((ValueError,KeyError)):
                fetch.validate_original_source_metadata(SpyActions(),*rows)
        for key,value in (("run_attempt",True),("run_attempt",2),("id",1),("run_id",0),
                          ("head_branch","wrong"),("head_sha","0"*40),("status","in_progress"),
                          ("conclusion","failure")):
            rows=list(sample());rows[2][0][key]=value
            with self.subTest(job=key), self.assertRaises(ValueError):
                fetch.validate_original_source_metadata(SpyActions(),*rows)
        for action in ("missing","duplicate","reverse","number","name","status","conclusion"):
            rows=list(sample());steps=rows[2][0]["steps"]
            if action=="missing":steps.pop()
            elif action=="duplicate":steps[1]=copy.deepcopy(steps[0])
            elif action=="reverse":steps.reverse()
            elif action=="number":steps[0]["number"]=True
            elif action=="name":steps[0]["name"]="Other"
            elif action=="status":steps[0]["status"]="queued"
            elif action=="conclusion":steps[0]["conclusion"]="skipped"
            with self.subTest(step=action), self.assertRaises(ValueError):
                fetch.validate_original_source_metadata(SpyActions(),*rows)

    def test_exact_jobs_reject_partial_duplicate_or_bool(self):
        for bad in ({"total_count":2,"jobs":[{}]},
                    {"total_count":True,"jobs":[{}]},
                    {"total_count":2,"jobs":[{},{}]},
                    {"total_count":0,"jobs":[]},
                    {"total_count":1,"jobs":"x"}):
            with self.subTest(bad=bad),self.assertRaises(ValueError):
                fetch.exact_jobs(lambda _:bad,99,1)
        calls=[]
        self.assertEqual(fetch.exact_jobs(lambda p:calls.append(p) or {"total_count":1,"jobs":[{}]},99,1),[{}])
        self.assertEqual(calls,["repos/Sh1kami/NEXORA/actions/runs/99/attempts/1/jobs?per_page=100"])

    def test_bounded_download(self):
        raw=b"synthetic archive bytes"
        digest=hashlib.sha256(raw).hexdigest()
        with tempfile.TemporaryDirectory() as root:
            root=Path(root)
            p=Proc(raw)
            with patch.object(fetch.subprocess,"Popen",return_value=p) as popen:
                fetch.download_archive(root/"positive.zip",123,digest,len(raw))
                self.assertEqual((root/"positive.zip").read_bytes(),raw)
                self.assertEqual(popen.call_args.args[0],
                    ["gh","api","repos/Sh1kami/NEXORA/actions/artifacts/123/zip"])
            for n,(example,pin,size,code) in enumerate(
                ((raw,digest,len(raw)-1,0),(raw,digest,len(raw)+1,0),
                 (raw,"0"*64,len(raw),0),(raw,digest,len(raw),1))):
                p=Proc(example,code)
                with patch.object(fetch.subprocess,"Popen",return_value=p), \
                     self.subTest(case=n),self.assertRaises(ValueError):
                    fetch.download_archive(root/f"negative{n}.zip",123,pin,size)
                if n==0:self.assertTrue(p.killed)
        with patch.object(fetch.subprocess,"Popen") as popen:
            for args in ((True,digest,len(raw)),(0,digest,len(raw)),(123,"x",len(raw)),
                         (123,digest,True),(123,digest,750_000_001)):
                with self.subTest(pin=args),self.assertRaises(ValueError):
                    fetch.download_archive(Path("/unused"),*args)
            popen.assert_not_called()

if __name__=="__main__":
    unittest.main()
