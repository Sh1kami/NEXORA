"""Disposable hosted Windows unsigned installer QA; not a release or signed candidate."""
import hashlib, json, os, re, socket, struct, subprocess, sys, tempfile, zlib
from pathlib import Path
SOURCE="60f34e9514d163c4a61ad18e808977ade43aa11b"
TREE="0105df4a453e857c6eca30479bbf48a9535f1807"
QA9_SOURCE="55e1c011043aa95993f03fc96c82d7af9105d83c"
QA9_TREE="9f0d91c0bc0affc5c45b47320f6de85c7126db34"
QA8_SOURCE="aeef2740b38df5e1d1a4d6123370c0f9f18eff43"
QA8_TREE="c3815545c8452c0e73d82435a0bc8cb9f80233f3"
SMOKE_PATH="packaging/smoke_windows.py"
SMOKE_PREVIOUS="1299648a49c3cda2be46c831a1a105c5fd7f895a"
SMOKE_QA9="6d73c7721051fe7acc051a9831f0fac8c9a081ad"
SMOKE_CURRENT="77525480ecac25fa4cb7d967ebd6cf1d29997ff4"
REVIEW_BASE="58d7390fa711da03875add912f1bac9f68da8577"
REVIEW_BASE_TREE="668ec39f233777b7d0aab68ccab2b74e31b3f1c8"
REVIEW_CHANGES={
  "src/desktop/actions.rs": [
    "M",
    "af70841aea6638d8714b9a75eddc6aa6c773178b"
  ],
  "src/desktop/media.rs": [
    "M",
    "acfd9c0aa99d4730d29e3b897b8419bd49c10c41"
  ],
  "src/farm.rs": [
    "M",
    "fa823fed5f6e618ecd7f4c8cad4509aeced2b6b5"
  ],
  "ui/src/App.svelte": [
    "M",
    "ea0fac20d83bde708d4a1b99bdf6bbe7c4888508"
  ],
  "ui/src/Chart.svelte": [
    "M",
    "15460b5866c675ad95873e3a2d811d3629d55fb7"
  ],
  "ui/src/ContextualHelp.svelte": [
    "A",
    "7afa9b252d000c0930418a3187cc7037e14d47b6"
  ],
  "ui/src/FarmCapture.svelte": [
    "M",
    "c32a07f294aabb9faeda798fe1954184dafe1d28"
  ],
  "ui/src/FarmSessionSummary.svelte": [
    "A",
    "0a0756b4c6f24b75ec32201ceed067202b951e98"
  ],
  "ui/src/FinanceDashboard.svelte": [
    "M",
    "45237a8a7f721aa5db7f58997714de160505e24c"
  ],
  "ui/src/Logo.svelte": [
    "M",
    "5c75bda88edee420e922ebb71cb4309e21564049"
  ],
  "ui/src/Operation.svelte": [
    "M",
    "16fb5884e0dc157f243db683f25be336c2f5aa37"
  ],
  "ui/src/Pages.svelte": [
    "M",
    "bbbf00cda22fec144010ecfd1ab621d3a257caff"
  ],
  "ui/src/PrivacyReview.svelte": [
    "A",
    "10bffbf9433de773d223bad00db2198e61f8c5a0"
  ],
  "ui/src/ProfileCenter.svelte": [
    "M",
    "350cf5fed71004df20c5f99a9bb75099065cfcd4"
  ],
  "ui/src/Settings.svelte": [
    "M",
    "ea6ea6d7a8cf56e9b6d659ee0c38a753a97420de"
  ],
  "ui/src/chart.ts": [
    "M",
    "cffb1e882e2c09211d6e5b21bbcff1c239db4007"
  ],
  "ui/src/contextual-help.ts": [
    "A",
    "741e38621e1f8dff19fa07a273b87e4ea574c362"
  ],
  "ui/src/entry-form.ts": [
    "A",
    "ad479b29335c44ce5ee610c28ae9b4390007fd82"
  ],
  "ui/src/farm-session-report.ts": [
    "A",
    "624fd18566c5651ac74e2caebf398822d728f264"
  ],
  "ui/src/farm-ui-state.ts": [
    "A",
    "4007e8ff6e8becd36aee0de8149fabbf3a5055b6"
  ],
  "ui/src/friendly-actions.ts": [
    "M",
    "6a04d887c126397f1d4bc467d60f269127b211c0"
  ],
  "ui/src/privacy-review.ts": [
    "A",
    "8423ede2b7611bfd30a73d6e709618f42a86264f"
  ],
  "ui/src/rose-sunset.css": [
    "M",
    "c869b629dced3f39819611b36db3d7c733237ce9"
  ],
  "ui/src/ui-text.ts": [
    "M",
    "1dfeed19d052ca92d719e1d68caefa1f64d5cecb"
  ],
  "ui/tests/chart-review.test.mjs": [
    "A",
    "6a9b6a45fb9dc017798da4f9c9dcc98f82806944"
  ],
  "ui/tests/contextual-help.test.mjs": [
    "A",
    "5518a29829acfd126345dd8291d7290fc7e573d6"
  ],
  "ui/tests/entry-form-review.test.mjs": [
    "A",
    "7619e341c40e1427b513a496e40f20408fcd5537"
  ],
  "ui/tests/farm-session-report.test.mjs": [
    "A",
    "a3d36c1d25dab68ba6281b2b63616f9e78b93ffa"
  ],
  "ui/tests/farm-ui-state.test.mjs": [
    "A",
    "d01215aa09c7b093ceae5b9e4860e23cd66febb4"
  ],
  "ui/tests/privacy-review.test.mjs": [
    "A",
    "cf5012cc7e77fbbca985bef333a9444565cb3308"
  ],
  "ui/tests/rose-operation.test.mjs": [
    "M",
    "8852c3cc8761e25bbe8c9dfb6da047f165dfd83e"
  ]
}
DESIGN_SOURCE="5404d0787f47b958c9d87bdfe6fa433391ad4170"
DESIGN_TREE="f3158ec344e306152f337cab7a40bec7fdac3550"
LEGAL_PATH="src/desktop/legal.rs"
LEGAL_BASE_BLOB="941a42a7be349d390834f96e6e35ecf41b10ee24"
LEGAL_BLOB="7d580ac8499eba9a2fa9817725345d3e9c51c57d"
PARENT="abb0dbcd95b3314b97d8d09cdbeb7d12cf12bd3f"
MAIN="9d36f18bcabaf55c2293906906f32ad32e2fb0e9"
MAIN_TREE="4725288d67c7afb6caa001d20b3061df1b894719"
V10_CONTROLLER="904139ea0a1b6ff209a17b90ad93c71b198e2353"
V10_CONTROLLER_TREE="2b7bf7d867d7fdd4935a6a6fcf2cbfb51464626b"
V9_CONTROLLER="a0e5656422120f2c939340aeba7699bfae210d8a"
V9_CONTROLLER_TREE="47f533041b18c80bbda2997a56b8d72b9d62c5ac"
V8_CONTROLLER="5f3e04485686b334e05f301a05f624adb2603fb3"
V8_CONTROLLER_TREE="7c015eefd0773b31845230deac0623b6861aa2f6"
V7_CONTROLLER="295567ae4d429c8db843f4931b5225c2df1fe065"
V7_CONTROLLER_TREE="855d3ef662d5d325f8f83e94d399a5a7a3624aa9"
V6_CONTROLLER="38125ae71bfe0119ad12d3eb898f9903990a3438"
V6_CONTROLLER_TREE="826b1ce1c7b7fb5b88f00c1df449e6f0717727c7"
V5_CONTROLLER="7d5378b857f092b7f99fc502e826ff825ffbadea"
V5_CONTROLLER_TREE="8f55228884558c48513a61baee9a71de2e20ea59"
V4_CONTROLLER="be318287f6f2b8e5f356691f898c3cd4c634d621"
V4_CONTROLLER_TREE="0bd52a83eff18762dd94da4fc404b86c43e544a0"
PREVIOUS_CONTROLLER="0000bbe420e720c9d9ba64e5f05a626f71bcfc56"
PREVIOUS_CONTROLLER_TREE="f93407815c206d0043c1f6fdb138fe71f5caf151"
UTF8_CONTROLLER="89ac92cd937f827b8b158d045c86a0057b58734d"
UTF8_CONTROLLER_TREE="ec03aab80ae9e6753a489d5afe229f38e0cc65a0"
ORIGINAL_CONTROLLER="6cfad9c71edaae3aebfbb0a8799b207c53cbf3e1"
ORIGINAL_CONTROLLER_TREE="a6c303b125db661a8fc7b7b0d50a2ea4e2128e94"
RAW_CORPUS_SHA="f1b56591eeed77220f9607bc2e6803048c3c47f23735238bbb8da0bbe582141c"
RAW_CORPUS_BYTES=34264971
ENDPOINT="https://example.invalid/nexora-rc6-native-qa"
VERSION="1.0.0-rc.6"
WORKFLOW=".github/workflows/rc6-unsigned-native-qa.yml"
HARNESS="packaging/rc6-unsigned-native-qa.py"
PRODUCT={
"Cargo.lock":"c3b04360fbf09ce425abdfec692e47176751d50b",
"Cargo.toml":"194d43d1e8d56b3ac74249a41803fd8e314d471f",
"assets/brand/nexora-mark.png":"a80bca749839c18f4f04138f2c90d6b05a2a69aa",
"assets/brand/nexora-mark.svg":"7602486b6d8a073ca092a03fbdfc118672bd82cc",
"packaging/generate_icon.py":"86311b8dbfe6854f19c09f6c963dab8e70f0fa8c",
"packaging/installer-scene.webp":"effd71da29a2d10b380342e46263ca948ad3f669",
"packaging/nexora.ico":"9f91745ff9e9a4ca135fc173001f6cf6829d1c31",
"packaging/nexora.rgba":"a5ff40a5fd470df1476a007e5d352e386b557471",
"packaging/wizard-brand.png":"e5e4272c00637a71a5386020de8f159f4b1a0fee",
"packaging/wizard-mark.png":"b0789db17df3f0e3f4d34109c0147d9fa02d731a",
"tauri.conf.json":"a4d5c6be13ed8d1ff1199852f09fb1ea2ff638a0",
"ui/package-lock.json":"502c3a625b73b4e08ca2286ae1e293d0144e401c",
"ui/package.json":"fdc504717604ba07b22937ae602f00dc9e5d4dd6",
}
RESET={"reset_native_smoke.py":"06126b26e2eaadcaf1ec3004f04e7599f1a77108","reset_native_smoke.mjs":"7c8241ce451175c84b7a52987f67dbbe520902e3"}
FORBIDDEN=("NEXORA_GOOGLE_CLIENT_ID","NEXORA_GOOGLE_DESKTOP_SECRET","NEXORA_UPDATE_SIGNING_KEY","NEXORA_UPDATE_PUBLIC_KEY","NEXORA_VEXORA_PATH","NEXORA_VEXORA_SHA256","NEXORA_ALLOW_QA_ENDPOINT_OVERRIDE","GH_TOKEN","GITHUB_TOKEN","ACTIONS_RUNTIME_TOKEN","ACTIONS_ID_TOKEN_REQUEST_TOKEN","QA_ARTIFACT_TOKEN")
STAGES={"startup","controller-and-product-guard","startup-helper-preflight","version-metadata","installer-identity-source","source-brand-bytes","preinstalled-webview","catalogue-proof","unsigned-pe","compiled-endpoints-and-icons","closed-loopback-proxy","native-smoke","installed-receipt","native-webview-flows","local-reset","final-byte-guard","proof-write"}
QA_STAGE="startup"
ERROR_TYPES={"RuntimeError","UnicodeDecodeError","UnicodeEncodeError","FileNotFoundError","PermissionError","OSError","AssertionError","ValueError","KeyError","TypeError","TimeoutExpired","CalledProcessError","JSONDecodeError","TOMLDecodeError","ConnectionError","WinError"}
def stage(name):
    global QA_STAGE
    if name not in STAGES:raise RuntimeError("invalid diagnostic stage")
    QA_STAGE=name
    print("START "+name,flush=True)
def require(value,label):
    if not value: raise RuntimeError(label)
def git(root,*args):
    return subprocess.check_output(["git","-C",str(root),*args],timeout=30)
def g(root,*args):return git(root,*args).decode("utf-8").strip()
def blob(raw):return hashlib.sha1(b"blob "+str(len(raw)).encode()+b"\0"+raw).hexdigest()
def sha(path):
    with path.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def guard(controller,source):
    require(os.name=="nt" and __debug__,"Windows/assertions required")
    for k,v in {"GITHUB_REPOSITORY":"Sh1kami/NEXORA","GITHUB_REPOSITORY_ID":"1493284579","GITHUB_REF":"refs/heads/main","GITHUB_ACTIONS":"true","GITHUB_EVENT_NAME":"workflow_dispatch","RUNNER_ENVIRONMENT":"github-hosted","RUNNER_OS":"Windows","GITHUB_RUN_ATTEMPT":"1"}.items():require(os.environ.get(k)==v,"hosted context invalid")
    head=os.environ.get("GITHUB_SHA","")
    require(re.fullmatch("[0-9a-f]{40}",head) and head==os.environ.get("APPROVED_CONTROLLER_SHA")==os.environ.get("GITHUB_WORKFLOW_SHA"),"controller approval invalid")
    require(not any(os.environ.get(k) for k in FORBIDDEN),"unexpected credential configuration")
    require(os.environ.get("NEXORA_CLOUD_ENDPOINT")==os.environ.get("NEXORA_AI_ENDPOINT")==ENDPOINT,"invalid endpoint gate")
    require(g(controller,"rev-parse","HEAD")==head and g(controller,"rev-list","--parents","-n","1","HEAD")==head+" "+V10_CONTROLLER and g(controller,"rev-parse","HEAD^1^{tree}")==V10_CONTROLLER_TREE,"controller ancestry invalid")
    require(set(g(controller,"diff","--name-status",V10_CONTROLLER,head).splitlines())=={"M\t"+WORKFLOW,"M\t"+HARNESS},"controller scope invalid")
    require(g(controller,"rev-list","--parents","-n","1",V10_CONTROLLER)==V10_CONTROLLER+" "+V9_CONTROLLER and g(controller,"rev-parse",V9_CONTROLLER+"^{tree}")==V9_CONTROLLER_TREE,"V10 controller ancestry invalid")
    require(set(g(controller,"diff","--name-status",V9_CONTROLLER,V10_CONTROLLER).splitlines())=={"M\t"+WORKFLOW,"M\t"+HARNESS},"V10 correction scope invalid")
    require(g(controller,"rev-list","--parents","-n","1",V9_CONTROLLER)==V9_CONTROLLER+" "+V8_CONTROLLER and g(controller,"rev-parse",V8_CONTROLLER+"^{tree}")==V8_CONTROLLER_TREE,"V9 controller ancestry invalid")
    require(set(g(controller,"diff","--name-status",V8_CONTROLLER,V9_CONTROLLER).splitlines())=={"M\t"+WORKFLOW,"M\t"+HARNESS},"V9 correction scope invalid")
    require(g(controller,"rev-list","--parents","-n","1",V8_CONTROLLER)==V8_CONTROLLER+" "+V7_CONTROLLER and g(controller,"rev-parse",V7_CONTROLLER+"^{tree}")==V7_CONTROLLER_TREE,"V8 controller ancestry invalid")
    require(set(g(controller,"diff","--name-status",V7_CONTROLLER,V8_CONTROLLER).splitlines())=={"M\t"+WORKFLOW,"M\t"+HARNESS},"V8 correction scope invalid")
    require(g(controller,"rev-list","--parents","-n","1",V7_CONTROLLER)==V7_CONTROLLER+" "+V6_CONTROLLER and g(controller,"rev-parse",V6_CONTROLLER+"^{tree}")==V6_CONTROLLER_TREE,"V7 ancestry invalid")
    require(set(g(controller,"diff","--name-status",V6_CONTROLLER,V7_CONTROLLER).splitlines())=={"M\t"+WORKFLOW,"M\t"+HARNESS},"V7 correction scope invalid")
    require(g(controller,"rev-list","--parents","-n","1",V6_CONTROLLER)==V6_CONTROLLER+" "+V5_CONTROLLER and g(controller,"rev-parse",V5_CONTROLLER+"^{tree}")==V5_CONTROLLER_TREE,"V6 controller ancestry invalid")
    require(set(g(controller,"diff","--name-status",V5_CONTROLLER,V6_CONTROLLER).splitlines())=={"M\t"+WORKFLOW,"M\t"+HARNESS},"V6 correction scope invalid")
    require(g(controller,"rev-list","--parents","-n","1",V5_CONTROLLER)==V5_CONTROLLER+" "+V4_CONTROLLER and g(controller,"rev-parse",V4_CONTROLLER+"^{tree}")==V4_CONTROLLER_TREE,"V5 controller ancestry invalid")
    require(set(g(controller,"diff","--name-status",V4_CONTROLLER,V5_CONTROLLER).splitlines())=={"M\t"+WORKFLOW,"M\t"+HARNESS},"V5 correction scope invalid")
    require(g(controller,"rev-list","--parents","-n","1",V4_CONTROLLER)==V4_CONTROLLER+" "+PREVIOUS_CONTROLLER and g(controller,"rev-parse",PREVIOUS_CONTROLLER+"^{tree}")==PREVIOUS_CONTROLLER_TREE,"V4 controller ancestry invalid")
    require(set(g(controller,"diff","--name-status",PREVIOUS_CONTROLLER,V4_CONTROLLER).splitlines())=={"M\t"+WORKFLOW,"M\t"+HARNESS},"V4 correction scope invalid")
    require(g(controller,"rev-list","--parents","-n","1",PREVIOUS_CONTROLLER)==PREVIOUS_CONTROLLER+" "+UTF8_CONTROLLER and g(controller,"rev-parse",UTF8_CONTROLLER+"^{tree}")==UTF8_CONTROLLER_TREE,"previous controller ancestry invalid")
    require(set(g(controller,"diff","--name-status",UTF8_CONTROLLER,PREVIOUS_CONTROLLER).splitlines())=={"M\t"+WORKFLOW,"M\t"+HARNESS},"previous correction scope invalid")
    require(g(controller,"rev-list","--parents","-n","1",UTF8_CONTROLLER)==UTF8_CONTROLLER+" "+ORIGINAL_CONTROLLER and g(controller,"rev-parse",ORIGINAL_CONTROLLER+"^{tree}")==ORIGINAL_CONTROLLER_TREE,"UTF8 controller ancestry invalid")
    require(set(g(controller,"diff","--name-status",ORIGINAL_CONTROLLER,UTF8_CONTROLLER).splitlines())=={"M\t"+WORKFLOW,"M\t"+HARNESS},"UTF8 correction scope invalid")
    require(g(controller,"rev-list","--parents","-n","1",ORIGINAL_CONTROLLER)==ORIGINAL_CONTROLLER+" "+MAIN and g(controller,"rev-parse",MAIN+"^{tree}")==MAIN_TREE,"original controller ancestry invalid")
    require(set(g(controller,"diff","--name-status",MAIN,ORIGINAL_CONTROLLER).splitlines())=={"A\t"+WORKFLOW,"A\t"+HARNESS},"original additive scope invalid")
    require(g(source,"rev-parse","HEAD")==SOURCE and g(source,"rev-parse","HEAD^{tree}")==TREE and g(source,"rev-list","--parents","-n","1","HEAD")==SOURCE+" "+QA9_SOURCE,"QA10 test-only source ancestry invalid")
    require(g(source,"rev-parse",QA9_SOURCE+"^{tree}")==QA9_TREE and g(source,"rev-list","--parents","-n","1",QA9_SOURCE)==QA9_SOURCE+" "+QA8_SOURCE,"QA9 test-only source ancestry invalid")
    require(set(g(source,"diff","--name-status",QA9_SOURCE,SOURCE).splitlines())=={"M\t"+SMOKE_PATH},"QA10 smoke-test scope invalid")
    require(blob(git(source,"show",QA9_SOURCE+":"+SMOKE_PATH))==SMOKE_QA9 and blob(git(source,"show",SOURCE+":"+SMOKE_PATH))==SMOKE_CURRENT,"QA10 smoke-test blob mismatch")
    require(g(source,"rev-parse",QA8_SOURCE+"^{tree}")==QA8_TREE and g(source,"rev-list","--parents","-n","1",QA8_SOURCE)==QA8_SOURCE+" "+REVIEW_BASE,"QA8 product ancestry invalid")
    require(set(g(source,"diff","--name-status",QA8_SOURCE,QA9_SOURCE).splitlines())=={"M\t"+SMOKE_PATH},"QA9 smoke-test scope invalid")
    require(blob(git(source,"show",QA8_SOURCE+":"+SMOKE_PATH))==SMOKE_PREVIOUS and blob(git(source,"show",QA9_SOURCE+":"+SMOKE_PATH))==SMOKE_QA9,"QA9 smoke-test blob mismatch")
    require(g(source,"rev-parse",REVIEW_BASE+"^{tree}")==REVIEW_BASE_TREE and g(source,"rev-list","--parents","-n","1",REVIEW_BASE)==REVIEW_BASE+" "+DESIGN_SOURCE,"product ancestry invalid")
    require(set(g(source,"diff","--name-status",REVIEW_BASE,QA8_SOURCE).splitlines())=={mode+"\t"+p for p,(mode,digest) in REVIEW_CHANGES.items()},"review product scope invalid")
    for p,(mode,digest) in REVIEW_CHANGES.items():
        require(blob(git(source,"show",SOURCE+":"+p))==digest,"review product blob mismatch")
    require(g(source,"rev-parse",DESIGN_SOURCE+"^{tree}")==DESIGN_TREE and g(source,"rev-list","--parents","-n","1",DESIGN_SOURCE)==DESIGN_SOURCE+" "+PARENT,"design product ancestry invalid")
    expected={("A" if p=="packaging/installer-scene.webp" else "M")+"\t"+p for p in PRODUCT}
    require(set(g(source,"diff","--name-status",PARENT,DESIGN_SOURCE).splitlines())==expected,"design product scope invalid")
    for p,h in PRODUCT.items():
        require(blob(git(source,"show",DESIGN_SOURCE+":"+p))==h and blob(git(source,"show",SOURCE+":"+p))==h,"product blob mismatch")
    require(set(g(source,"diff","--name-status",DESIGN_SOURCE,REVIEW_BASE).splitlines())=={"M\t"+LEGAL_PATH},"legal correction scope invalid")
    require(blob(git(source,"show",DESIGN_SOURCE+":"+LEGAL_PATH))==LEGAL_BASE_BLOB and blob(git(source,"show",SOURCE+":"+LEGAL_PATH))==LEGAL_BLOB,"legal correction blob mismatch")
    require(not g(source,"status","--porcelain","--untracked-files=no"),"tracked product changed")
def png(raw):
    require(raw[:8]==b"\x89PNG\r\n\x1a\n","bad PNG signature")
    pos=8;dims=None
    while pos<len(raw):
        require(pos+12<=len(raw),"truncated PNG")
        n=struct.unpack_from(">I",raw,pos)[0];end=pos+12+n
        require(end<=len(raw),"truncated PNG chunk")
        kind=raw[pos+4:pos+8];body=raw[pos+8:pos+8+n]
        require(zlib.crc32(kind+body)&0xffffffff==struct.unpack_from(">I",raw,pos+8+n)[0],"PNG CRC mismatch")
        if kind==b"IHDR":dims=list(struct.unpack_from(">II",body))
        pos=end
        if kind==b"IEND":break
    require(pos==len(raw) and dims and max(dims)<=4096 and min(dims)>0,"PNG dimension invalid")
    return dims
def ico(raw):
    require(len(raw)>6 and raw[:4]==b"\0\0\1\0","invalid ICO")
    n=struct.unpack_from("<H",raw,4)[0];require(1<=n<=32 and 6+n*16<=len(raw),"ICO count invalid")
    sizes=[];images=[]
    for i in range(n):
        pos=6+i*16;w,h=raw[pos] or 256,raw[pos+1] or 256
        size,off=struct.unpack_from("<II",raw,pos+8)
        require(size>0 and off>=6+n*16 and off+size<=len(raw),"ICO entry invalid")
        sizes.append([w,h]);images.append(hashlib.sha256(raw[off:off+size]).hexdigest())
    require([16,16] in sizes and [256,256] in sizes,"missing icon sizes")
    return sizes,images
def verify_source(source):
    stage("version-metadata")
    package=json.loads((source/"ui/package.json").read_text(encoding="utf-8"))
    lock=json.loads((source/"ui/package-lock.json").read_text(encoding="utf-8"))
    tauri=json.loads((source/"tauri.conf.json").read_text(encoding="utf-8"))
    import tomllib
    cargo=tomllib.loads((source/"Cargo.toml").read_text(encoding="utf-8"))
    cargo_lock=tomllib.loads((source/"Cargo.lock").read_text(encoding="utf-8"))
    require(package["version"]==lock["version"]==lock["packages"][""]["version"]==tauri["version"]==cargo["package"]["version"]==VERSION,"version metadata mismatch")
    require(any(p["name"]==cargo["package"]["name"] and p["version"]==VERSION for p in cargo_lock["package"]),"Cargo.lock version mismatch")
    stage("installer-identity-source")
    iss=(source/"packaging/nexora.iss").read_text(encoding="utf-8")
    for line in ("AppId=NEXORA.Desktop","DefaultDirName={localappdata}\\Programs\\NEXORA","PrivilegesRequired=lowest","SetupIconFile=nexora.ico","WizardImageFile=wizard-brand.png","WizardSmallImageFile=wizard-mark.png"):
        require(line in iss.splitlines(),"installer identity/art contract changed")
    stage("source-brand-bytes")
    arts={p:png(git(source,"show",SOURCE+":"+p)) for p in ("assets/brand/nexora-mark.png","packaging/wizard-brand.png","packaging/wizard-mark.png")}
    art=git(source,"show",SOURCE+":packaging/installer-scene.webp")
    require(art[:4]==b"RIFF" and art[8:12]==b"WEBP","invalid source WebP")
    sizes,_=ico(git(source,"show",SOURCE+":packaging/nexora.ico"))
    return {"png_dimensions":arts,"ico_sizes":sizes,"source_asset_git_blobs":True}
def pe_icon_match(path,expected):
    import ctypes as c
    from ctypes import wintypes as w
    k=c.WinDLL("kernel32",use_last_error=True)
    k.LoadLibraryExW.argtypes=[w.LPCWSTR,w.HANDLE,w.DWORD];k.LoadLibraryExW.restype=w.HMODULE
    k.FreeLibrary.argtypes=[w.HMODULE];k.FreeLibrary.restype=w.BOOL
    cb=c.WINFUNCTYPE(w.BOOL,w.HMODULE,c.c_void_p,c.c_void_p,c.c_ssize_t)
    k.EnumResourceNamesW.argtypes=[w.HMODULE,c.c_void_p,cb,c.c_ssize_t];k.EnumResourceNamesW.restype=w.BOOL
    k.FindResourceW.argtypes=[w.HMODULE,c.c_void_p,c.c_void_p];k.FindResourceW.restype=w.HANDLE
    k.LoadResource.argtypes=[w.HMODULE,w.HANDLE];k.LoadResource.restype=w.HANDLE
    k.SizeofResource.argtypes=[w.HMODULE,w.HANDLE];k.SizeofResource.restype=w.DWORD
    k.LockResource.argtypes=[w.HANDLE];k.LockResource.restype=c.c_void_p
    module=k.LoadLibraryExW(str(path),None,0x22);require(module,"PE resource open failed")
    found=[]
    @cb
    def collect(h,t,name,p):
        res=k.FindResourceW(h,name,t)
        if res:
            n=k.SizeofResource(h,res);data=k.LockResource(k.LoadResource(h,res))
            if data and 0<n<=10000000:found.append(hashlib.sha256(c.string_at(data,n)).hexdigest())
        return True
    try:
        require(k.EnumResourceNamesW(module,c.c_void_p(3),collect,0),"PE icon resource enumeration failed")
        return bool(set(found)&set(expected))
    finally:k.FreeLibrary(module)
def guard_webview():
    import winreg
    name=r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
    for root,view in ((winreg.HKEY_LOCAL_MACHINE,winreg.KEY_WOW64_32KEY),(winreg.HKEY_CURRENT_USER,0)):
        try:
            with winreg.OpenKey(root,name,access=winreg.KEY_READ|view) as key:
                value=winreg.QueryValueEx(key,"pv")[0]
                if isinstance(value,str) and value and value!="0.0.0.0":return
        except FileNotFoundError:pass
    raise RuntimeError("Preinstalled WebView2 required for offline installer smoke")
def smoke_failure_diagnostic(output):
    """Return only closed-vocabulary reason and reviewed source location; never raw child output."""
    tail=output[-65536:].decode("utf-8",errors="replace")
    allowed={"main","run_app","fresh_ledger","ordinary","wait","verify_installer","install","verify_game_mode","wait_for_widget","wait_for_game_exit","verify_corrupt_startup","verify_migration","verify_portable_upgrade","verify_upgrade_state","assert_auxiliary","assert_main_rounded","assert_main_caption_rejection","assert_main_caption_max_restore","assert_main_no_native_caption","assert_main_nc_rendering_disabled","verify_backdrops","test","check","start","__enter__","__exit__","sample","windows"}
    frames=re.findall(r'(?m)^  File "[^"\r\n]*[\\/]smoke_windows\.py", line ([1-9][0-9]{0,3}), in ([a-zA-Z_][a-zA-Z_0-9]*)\r?$',tail)
    frames=[(name,int(line)) for line,name in frames if name in allowed and 1<=int(line)<=1000]
    exception=re.findall(r'(?m)^(RuntimeError|AssertionError|TimeoutError|OSError|FileNotFoundError|PermissionError|ValueError|JSONDecodeError|UnicodeDecodeError):[^\r\n]*\r?$',tail)
    reason="unclassified"; category=exception[-1] if exception else "unknown"
    # Match exact reviewed prefixes, but never disclose window names, PID, path, or child text.
    patterns=(
        (r'(?m)^RuntimeError: Expected \{[^\r\n]*\}, observed windows \[\][ \t]*\r?$',"window-deadline-empty"),
        (r'(?m)^RuntimeError: Expected \{[^\r\n]*\}, observed windows \[[^\r\n]+\][ \t]*\r?$',"window-deadline-nonempty"),
        (r'(?m)^RuntimeError: Application PID [0-9]+ exited with code [0-9]+[ \t]*\r?$',"process-nonzero-exit"),
        (r'(?m)^RuntimeError: Application exited before showing \{[^\r\n]*\}[ \t]*\r?$',"process-exited-before-window"),
        (r'(?m)^TimeoutError: Application PID [0-9]+ did not exit[ \t]*\r?$',"process-close-timeout"),
        (r'(?m)^RuntimeError: The recovery dialog did not open[ \t]*\r?$',"recovery-window-deadline"),
        (r'(?m)^RuntimeError: Existing installation detected\. Installer verification skipped\.[ \t]*\r?$',"preexisting-installation"),
        (r'(?m)^RuntimeError: Game start did not show its widget:[^\r\n]*\r?$',"widget-not-shown"),
        (r'(?m)^RuntimeError: Game exit did not restore widget visibility:[^\r\n]*\r?$',"widget-not-restored"),
    )
    for pattern,code in patterns:
        if re.search(pattern,tail):reason=code;break
    location=">".join(f"{name}:{line}" for name,line in frames[-4:]) if frames else "unavailable"
    return f"SMOKE_DIAGNOSTIC reason={reason} exception={category} source={location}"

def run_case(args, cwd, env, timeout, label):
    result=subprocess.run(args,cwd=cwd,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=timeout)
    if result.returncode!=0 and QA_STAGE=="native-smoke":
        emit_geometry(result.stdout[-65536:].decode("utf-8",errors="replace"))
        print(smoke_failure_diagnostic(result.stdout),flush=True)
    require(result.returncode==0,label+" failed")
    print("PASS "+label,flush=True)
    return result.stdout
STARTUP_PAIR_SOURCE = r'''# Executed on the disposable, credential-free GitHub-hosted Windows runner only.
# Same product binary, source and existing smoke checks, with fresh profiles.
import importlib.util, json, os, re, shutil, sys, tempfile, traceback
from pathlib import Path
def safe_diagnostic(raw, work):
    text=raw[-12288:].decode("utf-8",errors="replace")
    tags=[]
    groups={
        "webview2":("webview2","corewebview","webview creation","failed to create webview"),
        "tauri-setup":("error while setting up app","tauri::","tauri error"),
        "wry":("wry::","wry-","wry error"),
        "tao":("tao::","tao-","tao error"),
        "com":("coinitialize","co_create_instance","class not registered","rpc_e_"),
        "event-loop":("event loop","event_loop","eventloop"),
        "unsupported":("not supported","e_notimpl"),
        "private-desktop":("non-interactive desktop","noninteractive desktop","window station","winsta0"),
        "tray":("system tray unavailable","tray icon","shell_traywnd","notification area"),
        "access-denied":("access is denied","permission denied","отказано в доступе"),
        "missing-path":("cannot find the path specified","cannot find the file specified"),
        "database":("sqlite","database is locked","ledger.sqlite3"),
        "installation-lock":("уже запущена или обновляется","app.lock"),
        "panic":("panicked at","panic occurred"),
        "rust-error":("error: ",),
        "window-timeout":("expected {","observed windows"),
    }
    low=text.casefold()
    for tag, needles in groups.items():
        if any(needle in low for needle in needles):tags.append(tag)
    ex=re.search(r"Application PID [0-9]+ exited with code ([0-9]{1,10})(?:\b|$)",text)
    code=int(ex.group(1)) if ex and int(ex.group(1))<=0xffffffff else None
    # Numeric code from narrow Windows error marker only; never echo raw message.
    hr=re.search(r"(?i)(?:HRESULT\s*[:=]?\s*|Error\s*\()0x([0-9a-f]{8})\b",text)
    locations=re.findall(r'(?i)(?:[/\\]|\b)(main|native|backdrop|update_paths|updates|start_menu|local_reset_restart)\.rs:([1-9][0-9]{0,3})(?::[0-9]+)?',text)
    line=">".join(f"{name.casefold()}:{number}" for name,number in locations[-3:])
    return "startup-tags="+(",".join(tags) or "unknown")+" exit="+(str(code) if code is not None else "unknown")+" hresult="+("0x"+hr.group(1).lower() if hr else "unknown")+" locations="+(line or "unknown")

def load_module(name,path):
    spec=importlib.util.spec_from_file_location(name,path)
    module=importlib.util.module_from_spec(spec)
    sys.modules[name]=module
    spec.loader.exec_module(module)
    return module
def capture_witness(desktop,work,mode):
    # Stat only; never expose paths or contents. A zero-byte stderr witness
    # distinguishes silence from an unclassified native diagnostic.
    try:
        logs=desktop.logs
        if not isinstance(logs,list) or len(logs)>32:raise ValueError("capture count")
        nonempty=0;total=0
        for index,item in enumerate(logs):
            path=item[2]
            if path!=work/("native-"+str(index)+".log") or path.is_symlink():raise ValueError("capture path")
            info=path.lstat()
            import stat
            if not stat.S_ISREG(info.st_mode) or getattr(info,"st_file_attributes",0)&0x400:raise ValueError("capture type")
            nonempty+=int(info.st_size>0);total=min(1000000,total+info.st_size)
            if mode=="private-probe" and len(logs)==1 and index==0 and info.st_size>0:
                with path.open("rb") as stream:
                    current=os.fstat(stream.fileno())
                    if not stat.S_ISREG(current.st_mode) or (current.st_dev,current.st_ino,current.st_size)!=(info.st_dev,info.st_ino,info.st_size):
                        raise ValueError("capture changed")
                    stream.seek(max(0,current.st_size-12288))
                    detail=safe_diagnostic(stream.read(12288),work)
                print("PAIR_STDERR mode=private-probe "+detail,flush=True)
        print(f"PAIR_CAPTURE mode={mode} logs={len(logs)} nonempty={nonempty} bytes_capped={total}",flush=True)
    except (OSError,ValueError,TypeError,IndexError,AttributeError):
        print("PAIR_CAPTURE mode="+mode+" status=unavailable",flush=True)

def main():
    if os.name!="nt" or os.environ.get("GITHUB_ACTIONS")!="true" or os.environ.get("RUNNER_ENVIRONMENT")!="github-hosted": raise RuntimeError("not hosted")
    root=Path(sys.argv[1]).resolve(strict=True)
    dist=Path(sys.argv[2]).resolve(strict=True)
    outer=Path(sys.argv[3]).resolve(strict=True)
    mode=sys.argv[4]
    assert mode in ("private-probe","default-probe","default-full")
    assert dist==root/"dist" and outer.is_dir()
    # Existing exact reviewed GUI process launcher inherits only stdin/stdout/stderr.
    smoke=load_module("smoke_windows",root/"packaging/smoke_windows.py")
    helper=load_module("vexora_native_smoke",root/"packaging/vexora_native_smoke.py")
    helper.redact_diagnostics=safe_diagnostic
    with tempfile.TemporaryDirectory(prefix=mode+"-",dir=outer,ignore_cleanup_errors=True) as folder:
        work=Path(folder)
        for key in ("APPDATA","LOCALAPPDATA","TEMP","TMP","USERPROFILE","HOME"):
            path=work/key.lower();path.mkdir()
            os.environ[key]=str(path)
        # tempfile caches the directory in its process; the child and exact
        # smoke test get independent fresh directories under this probe.
        tempfile.tempdir=str(work/"temp")
        result={}
        desktop=helper.diagnostic_desktop(smoke,work,result,work/"diagnostic.json",private=mode=="private-probe")
        original_enter=type(desktop).__enter__
        def checked_enter(self):
            value=original_enter(self)
            assert result.get("desktopMode")==("private-debug" if mode=="private-probe" else "hosted-interactive-default")
            print("DESKTOP_WITNESS mode="+mode+" explorer_tray="+str(result.get("explorerTrayPresent") is True).lower(),flush=True)
            if mode!="private-probe" and result.get("explorerTrayPresent") is not True:
                raise RuntimeError("hosted default tray unavailable")
            return value
        type(desktop).__enter__=checked_enter
        try:
            if mode=="default-full":
                # Same smoke.main, same product binaries, every original assertion.
                # The only substituted component is the already reviewed hosted
                # desktop launcher, with narrow inherited diagnostic handles.
                smoke.Desktop=lambda:desktop
                sys.argv=[str(root/"packaging/smoke_windows.py"),"--dist",str(dist)]
                smoke.main()
            else:
                exe=Path(shutil.copy2(dist/"Nexora.exe",work))
                for name in ("update.exe","update-recovery.exe"):shutil.copy2(dist/name,work)
                with desktop:
                    smoke.run_app(desktop,exe,measure=False)
            print("STARTUP_PAIR mode="+mode+" result=pass",flush=True)
            capture_witness(desktop,work,mode)
        except Exception as exc:
            capture_witness(desktop,work,mode)
            category=type(exc).__name__
            if category not in {"RuntimeError","AssertionError","TimeoutError","OSError","FileNotFoundError","PermissionError","ValueError","TypeError"}:category="other"
            # Only allowlisted Python function names and numeric line
            # numbers; never the exception value, filenames, or traceback text.
            allowed={"main","run_app","fresh_ledger","ordinary","wait","verify_installer","install","verify_game_mode","verify_corrupt_startup","verify_migration","verify_portable_upgrade","verify_upgrade_state","assert_auxiliary","assert_main_rounded","assert_main_caption_rejection","assert_main_caption_max_restore","assert_main_no_native_caption","assert_main_nc_rendering_disabled","verify_backdrops","test","check","start","__enter__","__exit__","sample","windows","wait_for_widget","wait_for_game_exit"}
            frames=[]
            for frame in traceback.extract_tb(exc.__traceback__):
                origin=Path(frame.filename).resolve()
                if origin in (root/"packaging/smoke_windows.py",root/"packaging/vexora_native_smoke.py") and frame.name in allowed and 1<=frame.lineno<=2000:
                    frames.append(frame.name+":"+str(frame.lineno))
            print("PAIR_TRACE mode="+mode+" frames="+(">".join(frames[-4:]) or "unknown"),flush=True)
            print("STARTUP_PAIR mode="+mode+" result=fail exception="+category+" "+safe_diagnostic(str(exc).encode("utf-8"),work),flush=True)
            raise SystemExit(1)
if __name__=="__main__":main()
'''

GEOMETRY_PATTERN=re.compile(r"WIDGET_GEOMETRY owner=goals at_ms=(0|100|400|1000|2000) dpi=([1-9][0-9]{0,4}) before=([1-9][0-9]{0,4})x([1-9][0-9]{0,4}) requested=([1-9][0-9]{0,4})x([1-9][0-9]{0,4}) actual=([1-9][0-9]{0,4})x([1-9][0-9]{0,4})")
def geometry_tuple(line):
    # Exact closed schema. Never log a partially matched string.
    match=GEOMETRY_PATTERN.fullmatch(line)
    if match is None:return None
    row=tuple(map(int,match.groups()))
    if any(not 0<n<=32768 for n in row[1:]):return None
    return row

def geometry_rows(output):
    rows=[]
    for line in output.splitlines():
        if line.startswith("WIDGET_GEOMETRY"):
            row=geometry_tuple(line)
            require(row is not None,"malformed widget geometry witness")
            rows.append(row)
            require(len(rows)<=10,"excess widget geometry witnesses")
    return rows

def check_geometry(output):
    # The reviewed smoke exercises two separate goals windows. If geometry
    # isn't present exactly twice, the full smoke cannot become green.
    rows=geometry_rows(output)
    require(len(rows)==10,"incomplete widget geometry witness")
    for offset in (0,5):
        series=rows[offset:offset+5]
        require([r[0] for r in series]==[0,100,400,1000,2000],"widget sample order invalid")
        _,dpi,width,height,target_w,target_h,_,_=series[0]
        require(abs(width-round(340*dpi/96))<=1 and abs(height-round(230*dpi/96))<=1,"widget baseline mismatch")
        require((target_w,target_h)==(width+40,height+20),"widget request invalid")
        for row in series:
            require(row[1:6]==series[0][1:6],"widget context changed")
        for row in (series[2],series[4]):
            require(row[6:]==(target_w,target_h),"widget resize parity failed")

def emit_geometry(output):
    # Diagnostic partial series are useful even on a failure, but not a pass.
    count=0
    for line in output.splitlines():
        if geometry_tuple(line) is not None and count<10:
            print(line,flush=True);count+=1

def parse_native_smoke(raw):
    output=raw.decode("utf-8",errors="strict")
    emit_geometry(output)
    check_geometry(output)
    # Only strip the ten fully verified structured geometry lines. Other
    # unexpected stdout remains fatal to the original JSON report parser.
    return json.loads("\n".join(line for line in output.splitlines() if geometry_tuple(line) is None))

def emit_pair_diagnostics(output):
    emit_geometry(output)
    # Child only emits known bounded diagnostic tokens; re-filter all output,
    # including library warnings and exceptions, before writing CI log.
    for line in output.splitlines():
        if len(line)<=240 and re.fullmatch(r"PAIR_TRACE mode=(?:private-probe|default-probe|default-full) frames=(?:unknown|[a-z_]+:[1-9][0-9]{0,3}(?:>[a-z_]+:[1-9][0-9]{0,3}){0,3})",line):
            # Recheck closed frame function vocabulary independently.
            approved={"main","run_app","fresh_ledger","ordinary","wait","verify_installer","install","verify_game_mode","verify_corrupt_startup","verify_migration","verify_portable_upgrade","verify_upgrade_state","assert_auxiliary","assert_main_rounded","assert_main_caption_rejection","assert_main_caption_max_restore","assert_main_no_native_caption","assert_main_nc_rendering_disabled","verify_backdrops","test","check","start","__enter__","__exit__","sample","windows","wait_for_widget","wait_for_game_exit"}
            frame_text=line.split(" frames=",1)[1]
            if frame_text=="unknown" or all(x.split(":",1)[0] in approved for x in frame_text.split(">")):
                print(line,flush=True)
            continue
        if len(line)<=160 and re.fullmatch(r"PAIR_CAPTURE mode=(?:private-probe|default-probe|default-full) (?:logs=(?:[0-9]|[12][0-9]|3[0-2]) nonempty=(?:[0-9]|[12][0-9]|3[0-2]) bytes_capped=(?:0|[1-9][0-9]{0,5}|1000000)|status=unavailable)",line):
            if " status=unavailable" in line:
                print(line,flush=True)
            else:
                values=[int(x.split("=")[1]) for x in line.split()[2:]]
                if values[1]<=values[0] and ((values[1]==0)==(values[2]==0)):
                    print(line,flush=True)
            continue
        if len(line)<=240 and re.fullmatch(r"DESKTOP_WITNESS mode=(?:private-probe|default-probe|default-full) explorer_tray=(?:true|false)|STARTUP_PAIR mode=(?:private-probe|default-probe|default-full) result=pass",line):
            print(line,flush=True)
            continue
        if len(line)<=320:
            match=re.fullmatch(r"(?:STARTUP_PAIR mode=(?:private-probe|default-probe|default-full) result=fail exception=(?:RuntimeError|AssertionError|TimeoutError|OSError|FileNotFoundError|PermissionError|ValueError|TypeError|other) |native \| |PAIR_STDERR mode=private-probe )startup-tags=([a-z0-9,-]+) exit=(unknown|[0-9]{1,10}) hresult=(?:unknown|0x[0-9a-f]{8}) locations=(unknown|[a-z_]+:[1-9][0-9]{0,3}(?:>[a-z_]+:[1-9][0-9]{0,3}){0,2})",line)
            if match:
                names=match.group(1).split(",")
                tags={"webview2","tauri-setup","wry","tao","com","event-loop","unsupported","private-desktop","tray","access-denied","missing-path","database","installation-lock","panic","rust-error","window-timeout"}
                locations={"main","native","backdrop","update_paths","updates","start_menu","local_reset_restart"}
                valid_tags=names==["unknown"] or len(names)==len(set(names)) and all(n in tags for n in names)
                valid_locations=match.group(3)=="unknown" or all(x.split(":",1)[0] in locations for x in match.group(3).split(">"))
                if valid_tags and valid_locations and (match.group(2)=="unknown" or int(match.group(2))<=0xffffffff):
                    print(line,flush=True)

def guard_startup_helpers(source,phase):
    # The same exact byte/mode guard runs at authenticated preflight and
    # immediately before execution. Report only fixed paths/categories.
    require(phase in ("preflight","execution"),"invalid helper phase")
    for path,expected in ((SMOKE_PATH,SMOKE_CURRENT),("packaging/vexora_native_smoke.py","19b1de4da072262df5d29e70b4a968fc57ae1e84")):
        name=Path(path).name
        try:
            actual=source/path
            raw=git(source,"cat-file","blob",expected)
            require(blob(raw)==expected and git(source,"ls-tree","HEAD","--",path)==f"100644 blob {expected}\t{path}\n".encode(),"startup helper canonical blob changed")
            require(actual.is_file() and not actual.is_symlink(),"startup helper unavailable")
            working=actual.read_bytes()
            # Only exact raw bytes or complete LF-to-CRLF conversion.
            if working==raw: outcome="exact"
            elif b"\r" not in raw and working==raw.replace(b"\n",b"\r\n"):outcome="exact-crlf"
            else:raise RuntimeError("startup diagnostic helper changed")
        except Exception:
            print("STARTUP_HELPER phase="+phase+" helper="+name+" result=rejected",flush=True)
            raise
        print("STARTUP_HELPER phase="+phase+" helper="+name+" result="+outcome,flush=True)

def startup_pair(source,dist,tmp,env):
    guard_startup_helpers(source,"execution")
    outcomes={}
    for mode in ("private-probe","default-probe"):
        print("PROBE_START mode="+mode,flush=True)
        result=subprocess.run([sys.executable,"-I","-B","-c",STARTUP_PAIR_SOURCE,str(source),str(dist),str(tmp),mode],
                              cwd=source,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=120)
        output=result.stdout[-65536:].decode("utf-8",errors="replace")
        emit_pair_diagnostics(output)
        outcomes[mode]=result.returncode==0 and f"STARTUP_PAIR mode={mode} result=pass" in output.splitlines()
    if not all(outcomes.values()):
        # If the usual hosted interactive desktop works while the private
        # desktop does not, execute all original smoke cases there for
        # diagnosis only. The original private failure remains FULLY RED.
        if outcomes["default-probe"] and not outcomes["private-probe"]:
            print("PROBE_START mode=default-full",flush=True)
            result=subprocess.run([sys.executable,"-I","-B","-c",STARTUP_PAIR_SOURCE,str(source),str(dist),str(tmp),"default-full"],
                                  cwd=source,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,timeout=420)
            output=result.stdout[-65536:].decode("utf-8",errors="replace").replace(chr(13)+chr(10),chr(10))
            emit_pair_diagnostics(output)
            # No raw child output. Only witness completion of exact main and
            # canonical existing report keys as a diagnostic, never release.
            complete=result.returncode==0 and "STARTUP_PAIR mode=default-full result=pass" in output.splitlines()
            if complete:
                begin=output.find('{'+chr(10)+'  "single_window"')
                end=output.find(chr(10)+"STARTUP_PAIR mode=default-full",begin) if begin>=0 else -1
                # The exact smoke JSON is not uploaded or printed. Validate
                # the report only after the original smoke assertions finish.
                try:
                    if begin<0 or end<0: raise ValueError("missing report")
                    check_geometry(output)
                    report=json.loads(output[begin:end])
                    complete=all(report.get(k)=="passed" for k in ("corrupt_database_unmodified_on_startup","isolated_install_uninstall","tray_game_start_exit","legacy_migration_and_backup")) and report.get("sqlite_schema")==21
                except (ValueError,TypeError,RuntimeError):complete=False
            print("DEFAULT_FULL_DIAGNOSTIC complete="+str(complete).lower()+" release_gate=red",flush=True)
        require(False,"startup pair incomplete; preserve private or hosted probe failure")
    print("PASS both isolated startup probes; original native smoke unchanged",flush=True)

def installer_receipt(dist,tmp,env):
    import winreg
    key=r"Software\Microsoft\Windows\CurrentVersion\Uninstall\NEXORA.Desktop_is1"
    views=[(root,view) for root in (winreg.HKEY_CURRENT_USER,winreg.HKEY_LOCAL_MACHINE) for view in (winreg.KEY_WOW64_32KEY,winreg.KEY_WOW64_64KEY)]
    def entries():
        rows=[]
        for root,view in views:
            try:
                with winreg.OpenKey(root,key,access=winreg.KEY_READ|view) as handle:
                    rows.append(winreg.QueryValueEx(handle,"DisplayVersion")[0])
            except FileNotFoundError:pass
        return rows
    require(not entries(),"preexisting install receipt")
    dest=tmp/"receipt-install"
    silent=["/VERYSILENT","/SUPPRESSMSGBOXES","/NORESTART","/SP-","/NOICONS"]
    try:
        run_case([str(dist/"Nexora-Setup.exe"),*silent,"/DIR="+str(dest)],dist,env,120,"installed exact version receipt")
        rows=entries();require(rows and all(isinstance(v,str) and v.rstrip(" ")==VERSION for v in rows),"actual installed version differs")
        require((dest/"nexora-installed").is_file(),"installed marker missing")
        for name in ("Nexora.exe","update.exe","update-recovery.exe"):require(sha(dest/name)==sha(dist/name),"installed binary mismatch")
    finally:
        uninstaller=dest/"unins000.exe"
        if uninstaller.is_file():run_case([str(uninstaller),*silent],dest,env,120,"receipt installation clean uninstall")
    require(not entries() and not (dest/"Nexora.exe").exists() and not (dest/"nexora-installed").exists(),"receipt uninstall failed")
def main():
    require(len(sys.argv)==4,"arguments")
    controller,source,phase=Path(sys.argv[1]).resolve(),Path(sys.argv[2]).resolve(),sys.argv[3]
    stage("controller-and-product-guard")
    guard(controller,source)
    print("PASS exact controller and product Git identity",flush=True)
    if phase=="preflight":
        stage("startup-helper-preflight")
        guard_startup_helpers(source,"preflight")
    arts=verify_source(source)
    if phase=="preflight":
        stage("preinstalled-webview")
        guard_webview()
        print("PASS exact source/controller/version/brand/installer identity and preinstalled WebView2",flush=True);return
    require(phase=="native","invalid phase")
    stage("catalogue-proof")
    receipt=Path(os.environ["RUNNER_TEMP"])/"nexora-rc6-catalogue-proof.json"
    require(receipt.is_file() and not receipt.is_symlink() and receipt.stat().st_size<=4096,"catalogue receipt unavailable")
    catalogue=json.loads(receipt.read_text(encoding="utf-8"))
    require(set(catalogue)=={"schema","source","controller","raw_sha256","raw_bytes","fixture_index_test","all_targets","embedded_digest_test","embedded_exact_bytes","supplied_corpus_test","supplied_article_count","real_network"},"catalogue receipt schema")
    require(catalogue["schema"]==1 and catalogue["source"]==SOURCE and catalogue["controller"]==os.environ["GITHUB_SHA"]
            and catalogue["raw_sha256"]==RAW_CORPUS_SHA and catalogue["raw_bytes"]==RAW_CORPUS_BYTES
            and type(catalogue["supplied_article_count"]) is int and catalogue["supplied_article_count"]>25000
            and catalogue["real_network"] is False and all(catalogue[x] is True for x in ("fixture_index_test","all_targets","embedded_digest_test","embedded_exact_bytes","supplied_corpus_test")),"catalogue receipt invalid")
    corpus=source/"target/legal-corpus-build.json"
    require(corpus.is_file() and corpus.stat().st_size==RAW_CORPUS_BYTES and sha(corpus)==RAW_CORPUS_SHA,"pinned corpus raw bytes changed")
    print("PASS pinned catalogue split QA receipt",flush=True)
    stage("unsigned-pe")
    dist=source/"dist"
    files={p:dist/p for p in ("Nexora.exe","update.exe","update-recovery.exe","Nexora-Setup.exe")}
    for p,f in files.items():require(f.is_file() and not f.is_symlink() and f.stat().st_size>0 and f.open("rb").read(2)==b"MZ","missing unsigned PE")
    require(files["Nexora.exe"].stat().st_size<=120000000 and files["update.exe"].stat().st_size<=120000000,"update limit")
    hashes={p:sha(f) for p,f in files.items()};require(hashes["update.exe"]==hashes["update-recovery.exe"],"recovery mismatch")
    stage("compiled-endpoints-and-icons")
    binary=files["Nexora.exe"].read_bytes()
    require(ENDPOINT.encode() in binary,"missing compile endpoint witness")
    prod=(source/"cloud/endpoint.txt").read_text(encoding="utf-8").strip().encode()
    ai=re.search(r'cargo:rustc-env=NEXORA_AI_ENDPOINT=([^"]+)',(source/"build.rs").read_text(encoding="utf-8"))
    require(prod and prod!=ENDPOINT.encode() and prod not in binary and ai and ai.group(1).encode() not in binary,"production endpoint present")
    require(not re.search(rb'[0-9]{6,}-[a-zA-Z0-9_-]{12,}\.apps\.googleusercontent\.com',binary),"OAuth literal present")
    _,expected=ico(git(source,"show",SOURCE+":packaging/nexora.ico"))
    require(pe_icon_match(files["Nexora.exe"],expected) and pe_icon_match(files["Nexora-Setup.exe"],expected),"compiled icon resource mismatch")
    print("PASS unsigned PE identity, non-production binary witness and app/setup icon resources",flush=True)
    stage("closed-loopback-proxy")
    with socket.socket() as probe:
        probe.settimeout(1);require(probe.connect_ex(("127.0.0.1",1))!=0,"closed proxy port occupied")
    env={k:v for k,v in os.environ.items() if k not in FORBIDDEN}
    env.update({"HTTP_PROXY":"http://127.0.0.1:1","HTTPS_PROXY":"http://127.0.0.1:1","ALL_PROXY":"http://127.0.0.1:1","NO_PROXY":"localhost,127.0.0.1","PYTHONOPTIMIZE":"0","PYTHONDONTWRITEBYTECODE":"1"})
    runner=Path(os.environ["RUNNER_TEMP"]).resolve()
    with tempfile.TemporaryDirectory(prefix="nexora-rc6-native-",dir=runner,ignore_cleanup_errors=True) as td:
        tmp=Path(td)
        for key in ("APPDATA","LOCALAPPDATA","TEMP","TMP","USERPROFILE","HOME"):
            p=tmp/key.lower();p.mkdir(exist_ok=True);env[key]=str(p)
        env["NEXORA_CAPTURE_DIR"]=str(tmp/"native-shots")
        stage("native-smoke")
        startup_pair(source,dist,tmp,env)
        smoke=run_case([sys.executable,"-B","packaging/smoke_windows.py","--dist",str(dist)],source,env,420,"actual installed/portable Windows native smoke")
        report=parse_native_smoke(smoke)
        for k in ("corrupt_database_unmodified_on_startup","isolated_install_uninstall","tray_game_start_exit","legacy_migration_and_backup"):require(report.get(k)=="passed","native smoke witness missing")
        require(report.get("sqlite_schema")==21,"SQLite schema witness mismatch")
        stage("installed-receipt")
        installer_receipt(dist,tmp,env)
        stage("native-webview-flows")
        run_case([sys.executable,"-B","packaging/tauri_native_test.py",str(files["Nexora.exe"]),"fresh","upgrade","offline","modes","modes-reopen"],source,env,900,"native WebView2 user flows")
        stage("local-reset")
        copied=[]
        try:
            for p,h in RESET.items():
                raw=git(controller,"cat-file","blob",h)
                require(blob(raw)==h,"reset test blob mismatch")
                dst=source/"packaging"/p
                with dst.open("xb") as f:f.write(raw)
                copied.append(dst)
            reset=tmp/"reset.json"
            run_case([sys.executable,"-B","packaging/reset_native_smoke.py",str(files["Nexora.exe"]),str(reset)],source,env,300,"exact local reset and automatic native restart")
            require(json.loads(reset.read_text(encoding="utf-8")).get("passed") is True,"reset proof missing")
        finally:
            for p in copied:p.unlink()
    stage("final-byte-guard")
    require(hashes=={p:sha(f) for p,f in files.items()},"unsigned binary changed")
    guard(controller,source)
    stage("proof-write")
    out=runner/"nexora-rc6-unsigned-native-proof";out.mkdir(exist_ok=False)
    result={"schema":1,"source":SOURCE,"source_tree":TREE,"controller":os.environ["GITHUB_SHA"],"version":VERSION,"sha256":hashes,"brand":arts,"catalogue":catalogue,"compiled_icons_match":True,"installed_portable_smoke":True,"installed_exact_version_receipt":True,"native_user_flows":True,"reset_native_qa":True,"synthetic_migration":True,"unsigned":True,"binary_uploaded":False,"release_candidate":False,"real_google":False,"production_deployed":False,"real_game":False,"signed_predecessor_rehearsal":False,"installer_interactive_visual_accepted":False,"runtime_closed_proxy":True}
    (out/"native-proof.json").write_text(json.dumps(result,sort_keys=True),encoding="utf-8")
    print("PASS proof-only unsigned QA; no released binary",flush=True)
if __name__=="__main__":
    try:main()
    except Exception as exc:
        category=type(exc).__name__
        category=category if category in ERROR_TYPES else "Other"
        print("FAIL stage="+(QA_STAGE if QA_STAGE in STAGES else "unknown")+" category="+category,flush=True)
        sys.exit(1)
