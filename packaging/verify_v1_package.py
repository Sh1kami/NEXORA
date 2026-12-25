"""Hosted-only packaged v1 identity probe; no network, sign, install, or profile use.

Copy only the three candidate portable binaries into a disposable empty folder.
Use actual PE version resources and both real updater --status entrypoints.
The app itself is exercised independently by the native user-flow smoke.
"""
import argparse
import ctypes as c
from ctypes import wintypes as w
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

VERSION, TARGET, SCHEMA = "1.0.0", "nexora-stable-v1.0.0", 2
NAMES = ("Nexora.exe", "Nexora-Setup.exe", "update.exe", "update-recovery.exe")


def need(condition, message):
    if not condition:
        raise RuntimeError(message)


def hash_file(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def state(folder):
    files={}
    for name in NAMES:
        path=folder/name
        need(path.is_file() and not path.is_symlink() and path.stat().st_size>0,"Invalid packaged executable")
        files[name]={"sha256":hash_file(path),"size":path.stat().st_size}
    need(files["update.exe"]==files["update-recovery.exe"] and
         all(files[name]["size"]<=120000000 for name in ("Nexora.exe","update.exe")),
         "Recovery differs or original updater size ceiling exceeded")
    return files


def resource_version(path):
    version=c.WinDLL("version",use_last_error=True)
    size=version.GetFileVersionInfoSizeW
    size.argtypes=(w.LPCWSTR,c.POINTER(w.DWORD));size.restype=w.DWORD
    get=version.GetFileVersionInfoW
    get.argtypes=(w.LPCWSTR,w.DWORD,w.DWORD,c.c_void_p);get.restype=w.BOOL
    query=version.VerQueryValueW
    query.argtypes=(c.c_void_p,w.LPCWSTR,c.POINTER(c.c_void_p),c.POINTER(w.UINT));query.restype=w.BOOL
    unused=w.DWORD();n=size(str(path),c.byref(unused))
    need(0<n<=1000000,"Missing/invalid PE version resource")
    buffer=c.create_string_buffer(n);pointer=c.c_void_p();length=w.UINT()
    need(get(str(path),0,n,buffer) and query(buffer,"\\",c.byref(pointer),c.byref(length)) and
         pointer.value and length.value>=52,"Unable to read actual file version resource")
    fields=c.cast(pointer,c.POINTER(w.DWORD*13)).contents
    need(fields[0]==0xFEEF04BD,"Invalid fixed version info signature")
    return f"{fields[2]>>16}.{fields[2]&0xffff}.{fields[3]>>16}"


def verify_status(reply):
    need(isinstance(reply,dict) and set(reply)=={"status","current_version","history","last_check"} and
         reply.get("status")=="ready" and reply.get("current_version")==VERSION,
         "Actual updater does not recognize the exact 1.0 package")
    need(reply.get("history")==[] and reply.get("last_check") is None,"Status probe is not a fresh isolated installation")
    return VERSION


def status(exe,root):
    env={name:os.environ[name] for name in ("SystemRoot","WINDIR","PATH","PATHEXT","SystemDrive","ComSpec",
        "NUMBER_OF_PROCESSORS","PROCESSOR_ARCHITECTURE") if name in os.environ}
    for name in ("LOCALAPPDATA","APPDATA","USERPROFILE","TEMP","TMP","WEBVIEW2_USER_DATA_FOLDER"):
        directory=root/name.lower();directory.mkdir(exist_ok=True);env[name]=str(directory)
    child=subprocess.run([str(exe),"--status"],cwd=str(exe.parent),env=env,encoding="utf-8",capture_output=True,
                         timeout=30,creationflags=getattr(subprocess,"CREATE_NO_WINDOW",0))
    need(child.returncode==0,"Actual packaged updater status failed")
    return verify_status(json.loads(child.stdout))


def main():
    parser=argparse.ArgumentParser();parser.add_argument("directory",type=Path);parser.add_argument("report",type=Path)
    args=parser.parse_args()
    source=os.environ.get("GITHUB_SHA","")
    need(os.name=="nt" and os.environ.get("GITHUB_ACTIONS")=="true" and os.environ.get("RUNNER_ENVIRONMENT")=="github-hosted" and
         re.fullmatch(r"[0-9a-f]{40}",source) and os.environ.get("RUNNER_TEMP"),"A disposable hosted Windows runner is required")
    folder=args.directory.resolve();files=state(folder)
    application=resource_version(folder/"Nexora.exe");installer=resource_version(folder/"Nexora-Setup.exe")
    need(application==installer==VERSION,"PE application/installer version is not 1.0.0")
    with tempfile.TemporaryDirectory(prefix="nexora-v1-version-",dir=os.environ["RUNNER_TEMP"]) as directory:
        root=Path(directory);portable=root/"portable";portable.mkdir()
        for name in ("Nexora.exe","update.exe","update-recovery.exe"):
            shutil.copy2(folder/name,portable/name)
            need(hash_file(portable/name)==files[name]["sha256"],"Version fixture copy changed")
        updater=status(portable/"update.exe",root);recovery=status(portable/"update-recovery.exe",root)
        need(not (portable/"nexora-data").exists(),"Status unexpectedly created a data profile")
    need(state(folder)==files,"Original package changed during version probe")
    report={"schema":SCHEMA,"target":TARGET,"version":VERSION,"source_sha":source,"host":"github-hosted-windows",
            "files":files,"application_resource":application,"installer_resource":installer,"updater_status":updater,"recovery_status":recovery}
    args.report.parent.mkdir(parents=True,exist_ok=True)
    with args.report.open("x",encoding="utf-8") as out:
        json.dump(report,out,indent=2);out.write("\n")
    print("NEXORA 1.0 application, installer and both updater entrypoints verified.")


if __name__=="__main__":
    main()
