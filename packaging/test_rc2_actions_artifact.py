import tempfile, unittest, zipfile
from pathlib import Path
from rc2_actions_artifact import *
class TestArtifact(unittest.TestCase):
    def test_run_binding(self):
        args=dict(source="a"*40,branch="preview/test",workflow=".github/workflows/test.yml",run_id=12,attempt=1,event="push",job="qa",steps=["Test"])
        run=dict(id=12,head_sha=args["source"],head_branch=args["branch"],path=args["workflow"],event="push",run_attempt=1,conclusion="success",status="completed",repository={"full_name":REPO},head_repository={"full_name":REPO})
        jobs=[{"name":"qa","conclusion":"success","steps":[{"name":"Test","conclusion":"success"}]}]
        validate_run(run,jobs,**args)
        for patch in ({"head_sha":"b"*40},{"run_attempt":2},{"conclusion":"failure"},{"head_repository":{"full_name":"other/repo"}}):
            with self.assertRaises(ValueError):validate_run(run|patch,jobs,**args)
    def test_artifact_identity(self):
        kwargs=dict(run_id=12,source="a"*40,artifact_id=99,name="expected",digest="b"*64)
        a={"id":99,"name":"expected","expired":False,"digest":"sha256:"+"b"*64,"workflow_run":{"id":12,"head_sha":"a"*40},"size_in_bytes":30}
        validate_artifact(a,**kwargs)
        with self.assertRaises(ValueError):validate_artifact(a|{"expired":True},**kwargs)
        with self.assertRaises(ValueError):validate_artifact(a|{"digest":"sha256:"+"c"*64},**kwargs)
    def test_safe_zip(self):
        with tempfile.TemporaryDirectory() as folder:
            p=Path(folder);archive=p/"a.zip"
            with zipfile.ZipFile(archive,"w") as z:z.writestr("proof/file.json",b"{}")
            unzip(archive,p/"ok",["proof"],["proof/file.json"])
            for i,bad in enumerate(["../escape","proof/../../../escape","proof/C:/drive","proof/invalid\\name"]):
                with zipfile.ZipFile(archive,"w") as z:z.writestr(bad,b"x")
                with self.assertRaises(ValueError):unzip(archive,p/str(i),["proof"],[])
if __name__=="__main__":unittest.main()
