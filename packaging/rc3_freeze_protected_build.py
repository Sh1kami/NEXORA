"""Provisional receipt for actual protected RC3 build (unsigned, unreviewed).
No credentials, network, installer execution or signing. This construction
check records actual new bytes; it does not approve the installer for phase 2.
"""
from __future__ import annotations
import argparse,hashlib,io,json,os,re,stat,struct,subprocess,types,zipfile
from pathlib import Path

REPO="Sh1kami/NEXORA"
ROOT=Path(__file__).absolute().parents[1]
VERSION="1.0.0-rc.3"
SOURCE="7ba01cab9efe21fc7dc7d1288a0785d53c51ddcf"
TREE="c4cc1868642b58714f6478b0fd4c55e48a771880"
PRODUCT="f2bb41ffa27989e9ab4333ddb6a8510891e84227"
RELEASED="658a4c51db11f997d76edd955da7e3b455ece03b"
OLD_PROOF="packaging/rc2_build_proof.py"
OLD_PROOF_BLOB="d9ccea3a7ce8b39b27a991a6bdee23ebd51c6b55"
MARKER_MODULE="packaging/rc3_validate_build_marker.py"
SIDE_SHA="4f56b75f5d35a090566d3d74de4692f92947be0cf86f9a31f3374e9a65e7651c"
SIDE_PROOF="b31f09ad481aa1a8c529fbc504c6a4c5873ba9147bbb205c136a747d6eff8692"
SIDE_SIZE=52503275
RAW=("Nexora.exe","update.exe","update-recovery.exe","Nexora-Setup.exe",f"NEXORA-Portable-{VERSION}.zip")

def need(ok,msg):
    if not ok:raise ValueError(msg)
def sha(raw):return hashlib.sha256(raw).hexdigest()
def blob_sha(raw):return hashlib.sha1(b"blob "+str(len(raw)).encode("ascii")+b"\0"+raw).hexdigest()

def git(repo,*args):
    p=subprocess.run(["git","-C",str(repo),*args],stdout=subprocess.PIPE,
                     stderr=subprocess.DEVNULL,check=True,timeout=30)
    need(len(p.stdout)<2_000_000,"Unexpected Git output")
    return p.stdout

def canonical_module(root,head,path,blob=None):
    raw=git(root,"show",f"{head}:{path}")
    need(0<len(raw)<=65536,"Trusted module exceeds bound")
    target=root/path
    ordinary(target.parent,"dir")
    info=target.lstat()
    need(stat.S_ISREG(info.st_mode) and not stat.S_ISLNK(info.st_mode)
         and not getattr(info,"st_file_attributes",0)&0x400
         and target.resolve(strict=True).is_relative_to(root.resolve(strict=True))
         and 0<info.st_size<=131072,"Unsafe trusted module")
    work=target.read_bytes()
    need(work==raw or (b"\r" not in raw and work==raw.replace(b"\n",b"\r\n")),
         "Module differs from committed bytes")
    need(blob is None or blob_sha(raw)==blob,"Original trusted helper differs")
    module=types.ModuleType(path.rsplit("/",1)[-1][:-3]);module.__file__=str(target)
    exec(compile(raw,module.__file__,"exec"),module.__dict__)
    return module

def is_provisional_inno(data):
    # Same structural RC2 PE bootstrap predicate, WITHOUT claiming new
    # exact Setup bytes independently approved. Later phase pins hash+size.
    try:
        if data[:2]!=b"MZ":return False
        pe=struct.unpack_from("<I",data,0x3c)[0]
        if pe<0x40 or data[pe:pe+4]!=b"PE\0\0":return False
        machine,sections=struct.unpack_from("<HH",data,pe+4)
        opt,chars=struct.unpack_from("<HH",data,pe+20)
        magic=struct.unpack_from("<H",data,pe+24)[0]
        return (machine,sections,opt,chars,magic)==(0x14c,11,224,0x102,0x10b)
    except (struct.error,IndexError):return False

def ordinary(path, kind):
    info=path.lstat()
    need(not stat.S_ISLNK(info.st_mode) and not getattr(info,"st_file_attributes",0)&0x400
         and (stat.S_ISDIR(info.st_mode) if kind=="dir" else stat.S_ISREG(info.st_mode)),
         "Unsafe output file or directory")

def read(path,limit):
    ordinary(path,"file");size=path.stat().st_size
    need(0<size<=limit,"Raw package exceeds bounds")
    raw=path.read_bytes()
    need(len(raw)==size,"File length changed while reading")
    return raw

def verify_distribution(dist,old):
    ordinary(dist,"dir")
    need(set(path.name for path in dist.iterdir())==set(RAW)|{"SHA256SUMS.txt"},
         "Unexpected distribution members")
    files={name:read(dist/name,250_000_000 if name in RAW[-2:] else 120_000_000)
           for name in RAW}
    need(all(old.is_pe(files[name]) for name in RAW[:3]),"App/updater is not AMD64 PE32+")
    need(files["update.exe"]==files["update-recovery.exe"],"Recovery updater bytes differ")
    old.extract_sidecar(files["Nexora.exe"],SIDE_SHA,SIDE_SIZE)
    need(is_provisional_inno(files["Nexora-Setup.exe"]),"Unexpected Inno installer structure")
    with zipfile.ZipFile(io.BytesIO(files[RAW[-1]])) as z:
        entries=z.infolist()
        need(len(entries)==3 and set(i.filename for i in entries)==set(RAW[:3]),
             "Portable ZIP member set differs")
        for i in entries:
            need(not i.is_dir() and not i.flag_bits&1 and
                 stat.S_IFMT(i.external_attr>>16) in (0,stat.S_IFREG) and
                 i.file_size==len(files[i.filename]) and z.read(i)==files[i.filename],
                 "Portable ZIP member bytes differ")
    # Actual reviewed build script emits exact ordered five hash rows, ASCII
    # line endings may be LF or Windows CRLF.
    expected="".join(f"{sha(files[name])}  {name}\n" for name in RAW).encode("ascii")
    summary=read(dist/"SHA256SUMS.txt",4096)
    need(summary in (expected,expected.replace(b"\n",b"\r\n")),
         "Build checksum list differs from actual bytes")
    return files

def prepare(root,controller,marker_hash):
    need(re.fullmatch(r"[a-f0-9]{40}",controller) and
         controller==os.environ.get("GITHUB_SHA"),
         "Reviewed controller SHA mismatch")
    need(not any(os.environ.get(k) for k in ("GH_TOKEN","GITHUB_TOKEN","NEXORA_UPDATE_SIGNING_KEY",
         "NEXORA_GOOGLE_DESKTOP_SECRET","NEXORA_GOOGLE_CLIENT_ID")),
         "Freeze must be credential-free")
    ordinary(root,"dir")
    need(root.resolve(strict=True)==root and
         git(root,"rev-parse","HEAD").decode().strip()==controller and
         not git(root,"status","--porcelain","--untracked-files=no").strip(),
         "Controller checkout changed")
    untracked=git(root,"status","--porcelain","--untracked-files=normal").decode("utf-8").splitlines()
    need(set(untracked).issubset({"?? candidate-src/","?? oauth-build-completed.json"}),
         "Unexpected files in protected controller worktree")
    binding=canonical_module(root,controller,MARKER_MODULE)
    context=binding.validate_context(os.environ,controller)
    for path,digest in ((binding.PIN,binding.PIN_HASH),(binding.VERIFIER,binding.VERIFIER_HASH)):
        need(sha(binding.committed_bytes(root,controller,path,65536))==digest,"Preflight source changed")
    binding.validate_marker(binding.committed_bytes(root,controller,binding.MARKER,binding.MAX_MARKER),marker_hash)
    context["controller_tree"]=git(root,"rev-parse","HEAD^{tree}").decode().strip()
    need(re.fullmatch(r"[a-f0-9]{40}",context["controller_tree"]),"Controller tree missing")
    candidate=root/"candidate-src";ordinary(candidate,"dir")
    need(candidate.resolve(strict=True)==candidate and
         git(candidate,"rev-parse","HEAD").decode().strip()==SOURCE and
         git(candidate,"rev-parse","HEAD^{tree}").decode().strip()==TREE and
         git(candidate,"rev-list","--parents","-n","1","HEAD").decode().split()==[SOURCE,PRODUCT] and
         git(candidate,"rev-list","--parents","-n","1",PRODUCT).decode().split()==[PRODUCT,RELEASED]
         and not git(candidate,"status","--porcelain","--untracked-files=no").strip(),
         "Reviewed candidate source/tree/ancestry changed")
    old=canonical_module(root,controller,OLD_PROOF,OLD_PROOF_BLOB)
    inputs=Path(os.environ["RUNNER_TEMP"])/"rc3-protected-build-inputs";ordinary(inputs,"dir")
    side=read(inputs/"verified-source-sidecar.json",1_000_000)
    need(sha(side)==SIDE_PROOF,"Original verified source sidecar proof changed")
    # Credential-bearing build step produced a deliberately minimal receipt
    # only after real build command success, with no credential values.
    metadata=old.strict_json(root/"oauth-build-completed.json")
    expected={"source_sha":SOURCE,"source_tree":TREE,"version":VERSION,
              "build_revision":SOURCE[:12],"controller_sha":controller,
              "build_run":context["build_run"],"build_attempt":1,
              "cloud_desktop_oauth_configured":True,"vexora_sha256":SIDE_SHA}
    need(set(metadata)==set(expected) and all(type(metadata[k]) is type(v) and metadata[k]==v
         for k,v in expected.items()),"Credential-bearing build receipt differs")
    files=verify_distribution(candidate/"dist",old)
    receipt=dict(metadata,controller_tree=context["controller_tree"],
      source_qa_sha="0731aa50fd51bef9eb686bdc508ef9b3181cecea",source_qa_run=51921694998,
      source_qa_attempt=1,source_qa_artifact_id=17902142810,
      source_qa_archive_sha256="fb4f4fd0b199ac1a398dd7f9af7c2e198a829cc5764ead017f55efaad757a932",
      source_qa_unsigned_proof_sha256="2a4d8a454321533cc4792e02e58eedc69a886aba80115b7d76e861e0d20c38f7",
      vexora_source_qa_sha="595f272bbced8b30e4cf7046819112831e5b2815",vexora_source_run=51820613020,
      vexora_size=SIDE_SIZE,source_sidecar_proof_sha256=SIDE_PROOF,
      files={name:sha(raw) for name,raw in files.items()},
      file_sizes={name:len(raw) for name,raw in files.items()},
      signed=False,published=False,real_google_authorized_packaged_lifecycle=False,
      physical_game_validation=False,production_deployed=False)
    output=root/"build-transfer";output.mkdir(exist_ok=False)
    package=output/"package";package.mkdir(exist_ok=False)
    for name,raw in files.items():
        with (package/name).open("xb") as target:target.write(raw)
        frozen=read(package/name,250_000_000)
        need(len(frozen)==receipt["file_sizes"][name] and sha(frozen)==receipt["files"][name],"Frozen bytes differ")
    with (output/"verified-source-sidecar.json").open("xb") as f:f.write(side)
    with (output/"build-attestation.json").open("x",encoding="utf-8",newline="\n") as f:
        json.dump(receipt,f,indent=2);f.write("\n")
    need(set(x.name for x in output.iterdir())=={"package","verified-source-sidecar.json","build-attestation.json"}
         and set(x.name for x in package.iterdir())==set(RAW), "Frozen transfer inventory differs")
    need(sha(read(output/"verified-source-sidecar.json",1_000_000))==SIDE_PROOF,
         "Frozen source sidecar proof differs")
    need(old.strict_json(output/"build-attestation.json")==receipt,"Frozen receipt differs")
    for name in RAW:
        frozen=read(package/name,250_000_000)
        need(len(frozen)==receipt["file_sizes"][name] and sha(frozen)==receipt["files"][name],
             "Frozen package differs before upload")
    print("Protected OAuth-configured unsigned package construction verified; independent exact native QA and owner review still required.")

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--approved-controller-sha",required=True)
    parser.add_argument("--approved-review-marker-sha256",required=True)
    args=parser.parse_args()
    prepare(ROOT,args.approved_controller_sha,args.approved_review_marker_sha256)

if __name__=="__main__":main()
