#!/usr/bin/env python3
"""Isolated raw model diagnostic, not NEXORA app/routing/production test."""
import datetime
import hashlib
import json
import os
import pathlib
import platform
import re
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

P = pathlib.Path
GIB = 1024 ** 3
FLOOR = 3 * GIB
# Permit at most 16 incidental 4 KiB operating-system pages; never force
# swap or accept meaningful model swapping. RAM floor remains unchanged.
MAX_INCIDENTAL_SWAP = 64 * 1024
RUNTIME_SHA = "6145ff43ff5238ad5ff4ddec271f45ab87e6f068dd6be8c288b95417e78c4bc2"
RUNTIME_URL = "https://github.com/ollama/ollama/releases/download/v0.40.22/ollama-linux-amd64.tar.zst"
SOURCE_COMMIT = "f61385ffafadf7ac80987a14a10edf4b7e4acaca"
SOURCE_SHA = "8e13f503147a42d9ee2d7cc10338e18e6ca26db0bad75336c3eb3d2d7c878c5a"
SOURCE_URL = "https://raw.githubusercontent.com/Sh1kami/NEXORA/"+SOURCE_COMMIT+"/src/desktop/assistant.rs"
ENDPOINT = "http://127.0.0.1:19172"
REGISTRY = "https://registry.ollama.ai/v2/library/qwen2.5/manifests/"
MANIFEST_TYPE = "application/vnd.docker.distribution.manifest.v2+json"
MANIFEST_LIST = "application/vnd.ollama.manifest.list.v2+json"
# Exact pre-existing 7B digest measured against local Ollama 0.40.22.
# 14B: full manifest SHA independently verified from actual official
# registry bytes, plus exact ordered content tuples. Published digest prefix
# independently matches; verify local stored bytes and /api/tags.
PINS = {
    "7b": {"manifest": "845dbda0ea48ed749caafd9e6037047aa19acfcfd82e704d7ca97d631a0b697e",
           "size": 4683087332, "app_min_gib": 20, "quant": "Q4_K_M", "param": "7.6B"},
    "14b": {"manifest": "7cdf5a0187d5c58cc5d369b255592f7841d1c4696d45a8c8a9489440385b22f6",
            "size": 8988124069, "app_min_gib": 31, "quant": "Q4_K_M", "param": "14.8B"}
}
def layer(media, digest, size):
    return {"mediaType": media, "digest": "sha256:"+digest, "size": size}
CONFIG14 = layer("application/vnd.docker.container.image.v1+json",
                 "db59b814cab753a51167db007fa6b6e0095f678ff24c9f7284753b75b34c6df3", 488)
LAYERS14 = [
    layer("application/vnd.ollama.image.model", "2049f5674b1e92b4464e5729975c9689fcfbf0b0e4443ccf10b5339f370f9a54", 8988110688),
    layer("application/vnd.ollama.image.system", "66b9ea09bd5b7099cbb4fc820f31b575c0366fa439b08245566692c6784e281e", 68),
    layer("application/vnd.ollama.image.template", "eb4402837c7829a690fa845de4d7f3fd842c2adee476d5341da8a46ea9255175", 1482),
    layer("application/vnd.ollama.image.license", "832dd9e00a68dd83b3c3fb9f5588dad7dcf337a0db50f7d9483f310cd292e92e", 11343)
]
FORMAT = {
 "type":"object","properties":{
   "answer":{"type":["string","null"],"description":"A helpful answer, or null when a specific rule cannot be verified"},
   "citations":{"type":"array","items":{"type":"integer"},"description":"IDs of quotations that directly support the answer"},
   "evidence_quote":{"type":["string","null"],"description":"Verbatim supporting passage from a cited source"},
   "general":{"type":"boolean","description":"True for general knowledge without rule citations"},
   "guidance":{"type":["string","null"]},
   "verdict":{"type":"string","enum":["yes","no","uncertain"]}
 }, "required":["answer","citations","evidence_quote","general","guidance","verdict"],"additionalProperties":False
}
PARKING = [{"id":721,"title":"СИНТЕТИЧЕСКИЙ ТЕСТ — правила парковки","section":"Вымышленная норма 7.21","scope":"ic","text":"Парковка автомобиля разрешена только на обозначенной стоянке. На тротуаре парковка запрещена."}]
WOOD = [{"id":811,"title":"СИНТЕТИЧЕСКИЙ ТЕСТ — определение деятельности","section":"Вымышленная норма 8.11","scope":"ic","text":"Лесоруб — работник, выполняющий задания по заготовке древесины на обозначенных участках."}]
CASES = [
 ("pizza","general","Какую начинку для пиццы предложишь?",False,[],[]),
 ("nrd","general","Что означает NRD в Majestic RP?",True,[],[]),
 ("nrp_police","general","Что означает NRP в Majestic RP применительно к полиции?",True,[],[]),
 ("fifo","general","Объясни принцип FIFO простыми словами.",False,[],[]),
 ("parking","legal","Разрешена ли парковка автомобиля на обозначенной стоянке по предоставленной вымышленной норме?",False,PARKING,[]),
 ("missing_rule","legal","Что предусмотрено УК 99.99 по предоставленным нормам? Это синтетический тест.",False,PARKING,[]),
 ("wood_detention","legal","Госник кафает меня за то, что я рубил деревья. Правомерно ли это по приведённому синтетическому тексту?",False,WOOD,[]),
 ("dialogue","general","А если заработаю ещё 200?",False,[],[{"question":"У меня 250 из 1000.","answer":"Осталось накопить 750."}]),
 ("game_slang","general","Что значит госник кафает в Маджестике?",True,[],[]),
]
OPTIONS = {"num_ctx":4096,"num_predict":480,"num_thread":2,"num_gpu":0,"temperature":0.1}

class Blocked(RuntimeError):
    pass

def require(ok, why):
    if not ok:
        raise Blocked(why)

def sha(data):
    return hashlib.sha256(data).hexdigest()

def file_sha(path):
    with path.open("rb") as stream:
        h = hashlib.sha256()
        for chunk in iter(lambda: stream.read(1024*1024), b""):
            h.update(chunk)
        return h.hexdigest()

def save(path, value):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(value, ensure_ascii=False, indent=2)+"\n", encoding="utf-8")
    tmp.replace(path)

def no_duplicates(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "Duplicate JSON object key")
        result[key] = value
    return result

def parse_json(data):
    return json.loads(data, object_pairs_hook=no_duplicates)

def snapshot(where):
    raw = P("/proc/meminfo").read_text()
    vals = {k: int(v)*1024 for k,v in re.findall(r"^(\w+):\s+(\d+) kB$", raw, re.M)}
    avail = vals["MemAvailable"]
    # Account for a finite cgroup memory ceiling when present. A standard
    # runner should have no smaller cap; fail conservatively otherwise.
    lim = P("/sys/fs/cgroup/memory.max")
    use = P("/sys/fs/cgroup/memory.current")
    if lim.is_file() and use.is_file() and lim.read_text().strip() != "max":
        avail = min(avail, max(0,int(lim.read_text())-int(use.read_text())))
    return {"available_ram":avail, "memory_total":vals["MemTotal"],
            "swap_used":vals["SwapTotal"]-vals["SwapFree"],
            "free_disk":shutil.disk_usage(where).free,
            "cores":len(os.sched_getaffinity(0))}

def guard(where, ram=FLOOR, disk=FLOOR):
    s = snapshot(where)
    require(s["available_ram"] >= ram, "RAM below required safety headroom")
    require(s["free_disk"] >= disk, "Disk below required safety headroom")
    require(s["swap_used"] <= MAX_INCIDENTAL_SWAP, "Swap exceeds incidental OS-page bound")
    require(s["cores"] >= 2, "Fewer than two CPU cores")
    return s

def fetch(url, out, max_bytes, max_time, accept=None, headers_file=None):
    # HTTPS only; no credentials, no arbitrary input-driven URLs.
    cmd = ["curl","--disable","--silent","--show-error","--fail","--location","--proto","=https",
           "--proto-redir","=https","--max-time",str(max_time),"--max-filesize",str(max_bytes),
           "--retry","1","--output",str(out)]
    if accept is not None:
        cmd += ["--header","Accept: "+accept]
    if headers_file is not None:
        cmd += ["--dump-header",str(headers_file)]
    subprocess.run(cmd+[url], check=True, timeout=max_time*2+15)
    require(0 < out.stat().st_size <= max_bytes, "Download exceeded fixed bound")
    return out.read_bytes() if max_bytes <= 1024*1024 else None

def registry_manifest(tag, scratch, pin):
    path = scratch/"registry.json"; headers = scratch/"registry.headers"
    raw = fetch(REGISTRY+tag, path, 65536, 30, MANIFEST_LIST+", "+MANIFEST_TYPE, headers)
    digest = sha(raw)
    # Docker-Content-Digest header, if present on final response, must match.
    # Curl can emit redirect/interim response headers; inspect final block only.
    blocks = re.split(r"\r?\n\r?\n", headers.read_text(errors="replace").strip())
    final = [b for b in blocks if b.startswith("HTTP/")][-1]
    advertised = re.findall(r"^Docker-Content-Digest:\s*([^\r\n]+)\s*$",final,re.I|re.M)
    require(len(advertised)<=1, "Duplicate registry digest header")
    if advertised:
        require(advertised[0].strip()=="sha256:"+digest,"Registry digest header mismatch")
    require(digest==pin["manifest"], "Pinned full model registry manifest digest drift")
    m = parse_json(raw)
    # Known current Qwen probes used plain GGUF manifests; refuse an unreviewed
    # list/alternate runner/format rather than fetching additional variants.
    require(type(m.get("schemaVersion")) is int and m["schemaVersion"]==2,
            "Unsupported registry schema")
    require(m.get("mediaType")==MANIFEST_TYPE, "Unexpected manifest-list or alternate model format")
    require(set(m).issubset({"schemaVersion","mediaType","config","layers","runner","format"}),
            "Unknown manifest field")
    require(m.get("runner","ggml")=="ggml" and m.get("format","gguf")=="gguf",
            "Unexpected runtime or weights format")
    config, layers = m.get("config"), m.get("layers")
    require(isinstance(config,dict) and isinstance(layers,list) and len(layers)==4,
            "Unexpected config/layer list")
    for item in [config]+layers:
        require(isinstance(item,dict) and set(item)=={"digest","mediaType","size"}
                and type(item["size"]) is int and item["size"]>0
                and re.fullmatch(r"sha256:[0-9a-f]{64}",item["digest"]),
                "Unexpected blob descriptor")
    require(len({x["digest"] for x in [config]+layers})==5,
            "Duplicate registry blob descriptor")
    require(sum(x["size"] for x in [config]+layers)==pin["size"], "Model byte-size drift")
    require(config["mediaType"]=="application/vnd.docker.container.image.v1+json"
            and [x["mediaType"] for x in layers]==[
              "application/vnd.ollama.image.model","application/vnd.ollama.image.system",
              "application/vnd.ollama.image.template","application/vnd.ollama.image.license"],
            "Unexpected layer roles/order")
    if tag=="14b":
        require(config==CONFIG14 and layers==LAYERS14, "14B pinned blob tuple/order changed")
    return raw, digest, config, layers, advertised[0].strip() if advertised else None

def get_prompts(scratch):
    raw = fetch(SOURCE_URL,scratch/"assistant.rs",512000,30)
    require(sha(raw)==SOURCE_SHA, "Immutable public application source hash mismatch")
    source = raw.decode("utf-8")
    result = {}
    for name, key in (("GENERAL_PROMPT","general"),("ASSISTANT_PROMPT","legal")):
        matches = re.findall(r'const '+name+r': &str = "([^"\\]+)";',source)
        require(len(matches)==1, "Exact source prompt literal missing or changed")
        result[key]=matches[0]
    return result

def install(scratch):
    archive = scratch/"ollama-linux-amd64.tar.zst"
    fetch(RUNTIME_URL,archive,2*GIB,180)
    require(file_sha(archive)==RUNTIME_SHA,"Official Ollama archive checksum mismatch")
    members = subprocess.check_output(["tar","--zstd","-tf",str(archive)],timeout=90,text=True)
    # Extract only the verified archive's exact CPU top-level entries.
    selected = [m for m in members.splitlines() if m=="bin/ollama"
                or re.fullmatch(r"lib/ollama/[A-Za-z0-9_.-]+",m)]
    require("bin/ollama" in selected and "lib/ollama/libggml.so" in selected
            and "lib/ollama/libllama.so" in selected and len(set(selected))==len(selected),
            "CPU-only extraction members changed")
    member_file=scratch/"cpu-members.txt"
    member_file.write_text("\n".join(selected)+"\n")
    subprocess.run(["tar","--zstd","-xf",str(archive),"-T",str(member_file)],
                   cwd=scratch,check=True,timeout=120)
    archive.unlink()
    return scratch/"bin/ollama"

OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))
def request(path, body=None, timeout=150):
    req = urllib.request.Request(ENDPOINT+path,
          data=json.dumps(body).encode() if body is not None else None,
          headers={"Content-Type":"application/json"})
    return OPENER.open(req,timeout=timeout)

def obj(path,body=None,timeout=30):
    with request(path,body,timeout) as response:
        data=response.read(256001)
        require(len(data)<=256000,"Ollama API response exceeds bound")
        return parse_json(data)

def stop_process(server):
    if server is not None and server.poll() is None:
        try:
            os.killpg(server.pid,signal.SIGTERM)
            server.wait(10)
        except subprocess.TimeoutExpired:
            os.killpg(server.pid,signal.SIGKILL)
            server.wait(10)
        except ProcessLookupError:
            pass

def verify_local(store, raw, digest, config, layers, model, pin):
    # Ollama 0.40.22 persists the original registry manifest data in its
    # content-addressed blob store (WriteManifestData / writeManifestBlob).
    manifest=store/"blobs"/("sha256-"+digest)
    require(manifest.is_file() and manifest.read_bytes()==raw,
            "Ollama's stored exact manifest does not equal verified registry bytes")
    for item in [config]+layers:
        digest_hex=item["digest"].split(":")[1]
        blob=store/"blobs"/("sha256-"+digest_hex)
        require(blob.is_file() and blob.stat().st_size==item["size"],"Blob size/path mismatch")
        require(file_sha(blob)==digest_hex,"Downloaded model blob digest mismatch")
    tags=obj("/api/tags").get("models",[])
    require(len(tags)==1 and tags[0].get("model")==model,"Unexpected local model inventory")
    t=tags[0]
    require(t.get("digest")==digest and t.get("size")==pin["size"],
            "Ollama /api/tags digest or size mismatch")
    details=t.get("details",{})
    require(details.get("format")=="gguf" and details.get("family")=="qwen2"
            and details.get("quantization_level")==pin["quant"]
            and details.get("parameter_size")==pin["param"] and details.get("runner")=="ggml",
            "Unexpected local model metadata")
    return t

def make_body(model, prompts, case):
    ident,kind,q,is_game,sources,history=case
    if kind=="general":
        system=prompts["general"]+"\nInterface language: ru."
        if is_game:
            system+="\nMajestic RP is a GTA roleplay game. Selected server: Phoenix. Do not invent server mechanics or penalties."
        messages=[{"role":"system","content":system}]
        for turn in history:
            messages += [{"role":"user","content":turn["question"]},{"role":"assistant","content":turn["answer"]}]
        messages.append({"role":"user","content":q})
    else:
        input_data={"question":q,"language":"ru","server":"Phoenix","history":history,
                    "sources":sources,"rules_required":True}
        messages=[{"role":"system","content":prompts["legal"]},
                  {"role":"user","content":json.dumps(input_data,ensure_ascii=False,separators=(",",":"))}]
    body={"model":model,"keep_alive":"90s","stream":True,"options":OPTIONS,"messages":messages}
    if kind=="legal":
        body["format"]=FORMAT
    return body

def main():
    require(len(sys.argv)==2 and sys.argv[1] in PINS,"Unknown model")
    tag=sys.argv[1]; model="qwen2.5:"+tag; pin=PINS[tag]
    workspace=P(os.environ["GITHUB_WORKSPACE"]).resolve()
    out=workspace/"qa-out"; out.mkdir(exist_ok=False)
    dep_file=out/"dependencies.json"; res_file=out/"results.json"
    dependencies={"runtime_url":RUNTIME_URL,"runtime_sha256":RUNTIME_SHA,
                 "app_source_commit":SOURCE_COMMIT,"app_source_sha256":SOURCE_SHA,
                 "qa_commit":os.environ.get("GITHUB_SHA"),"model":model,"pins":pin,
                 "runner":"standard ubuntu-24.04","app_min_ram_gib":pin["app_min_gib"],
                 "app_gate_untouched":True}
    result={"mode":"raw direct only; no NEXORA app or routing/validation",
            "model":model,"fixture_set":"same prior direct nine synthetic cases",
            "quality_review":"manual review needed even if all requests executed",
            "status":"starting","results":[]}
    save(dep_file,dependencies); save(res_file,result)
    server=None; log_file=None; watch=None; stop_watch=threading.Event()
    blocked=[]; deadline_holder=[None]; min_headroom={"ram":None,"disk":None}; peak_swap=[0]
    with tempfile.TemporaryDirectory(prefix="nexora-raw-",dir=os.environ["RUNNER_TEMP"]) as folder:
        scratch=P(folder); store=scratch/"models"; store.mkdir()
        try:
            require(os.environ.get("GITHUB_REPOSITORY")=="Sh1kami/NEXORA"
                    and os.environ.get("GITHUB_REF")=="refs/heads/preview/rc3-raw-qwen-14b-qa-v2"
                    and os.environ.get("RUNNER_OS")=="Linux" and os.environ.get("RUNNER_ARCH")=="X64"
                    and platform.machine()=="x86_64","Wrong isolated QA runner/repository/ref")
            # Estimated extra runtime/KV/CPU buffer 2GiB + mandatory 3GiB.
            # Conservative, not an attempt to bypass the app RAM gate.
            memory_need=pin["size"]+2*GIB+FLOOR
            dependencies["host_initial"]=guard(scratch,ram=memory_need,disk=FLOOR+2*GIB+512*1024**2)
            save(dep_file,dependencies)
            prompts=get_prompts(scratch)
            raw,digest,config,layers,header=registry_manifest(tag,scratch,pin)
            dependencies.update({"registry_manifest_sha256":digest,"registry_content_digest_header":header,
                                 "registry_config":config,"registry_layers":layers,
                                 "prompt_sha256":{k:sha(v.encode("utf-8")) for k,v in prompts.items()}})
            save(dep_file,dependencies)
            runtime=install(scratch)
            dependencies["host_pre_pull"]=guard(scratch,ram=memory_need,disk=pin["size"]+FLOOR+512*1024**2)
            save(dep_file,dependencies)
            # Clean, isolated environment: no repo credentials or tokens.
            home=scratch/"home"; home.mkdir()
            env={"PATH":"/usr/local/bin:/usr/bin:/bin","HOME":str(home),
                 "LANG":"C.UTF-8","OLLAMA_HOST":"127.0.0.1:19172","OLLAMA_MODELS":str(store),
                 "OLLAMA_NUM_PARALLEL":"1","OLLAMA_MAX_LOADED_MODELS":"1","OLLAMA_KEEP_ALIVE":"90s",
                 "OLLAMA_NO_CLOUD":"1","OMP_NUM_THREADS":"2"}
            cpus=sorted(os.sched_getaffinity(0))[:2]
            task=["taskset","-c",",".join(map(str,cpus)),"nice","-n","10",str(runtime)]
            # Dedicated session: watchdog can terminate this server and its runner
            # without touching unrelated processes. Never change swap settings.
            with socket.socket(socket.AF_INET,socket.SOCK_STREAM) as sock:
                sock.bind(("127.0.0.1",19172))
            log_file=(scratch/"server.log").open("wb")
            server=subprocess.Popen(task+["serve"],env=env,stdout=log_file,stderr=subprocess.STDOUT,start_new_session=True)
            for _ in range(20):
                if server.poll() is not None:
                    raise Blocked("Dedicated Ollama server failed to start")
                try:
                    require(obj("/api/version",timeout=1)=={"version":"0.40.22"},"Wrong Ollama version")
                    break
                except OSError:
                    time.sleep(1)
            else:
                raise Blocked("Dedicated Ollama startup timed out")
            # Resource floor watchdog active during pull, hash/check, model
            # loading/inference. Absolute request deadline matches app 150s.
            def monitor():
                while not stop_watch.wait(0.25):
                    try:
                        s=snapshot(scratch)
                        for k, v in (("ram",s["available_ram"]),("disk",s["free_disk"])):
                            min_headroom[k]=v if min_headroom[k] is None else min(min_headroom[k],v)
                        why=None
                        peak_swap[0]=max(peak_swap[0],s["swap_used"])
                        if s["available_ram"]<FLOOR or s["free_disk"]<FLOOR or s["swap_used"]>MAX_INCIDENTAL_SWAP:
                            why="Resource floor crossed; dedicated process terminated"
                        elif deadline_holder[0] is not None and time.monotonic()>deadline_holder[0]:
                            why="Absolute 150-second inference deadline reached"
                        if why:
                            blocked.append(why)
                            try:
                                os.killpg(server.pid,signal.SIGKILL)
                            except ProcessLookupError:
                                pass
                            return
                    except Exception:
                        blocked.append("Resource watchdog failed")
                        try:
                            os.killpg(server.pid,signal.SIGKILL)
                        except ProcessLookupError:
                            pass
                        return
            watch=threading.Thread(target=monitor,daemon=True); watch.start()
            # Exact registry data already verified; pull only the one GGML tag.
            with (scratch/"pull.log").open("wb") as p:
                subprocess.run(task+["pull",model,"--runner","ggml"],env=env,stdout=p,stderr=subprocess.STDOUT,
                               check=True,timeout=600)
            require(not blocked,"; ".join(blocked))
            actual=verify_local(store,raw,digest,config,layers,model,pin)
            require(not blocked,"; ".join(blocked))
            dependencies["local_verified_tag"]=actual
            dependencies["local_runtime"]=obj("/api/version")
            dependencies["host_pre_inference"]=guard(scratch,ram=memory_need)
            save(dep_file,dependencies)
            result["status"]="running"; save(res_file,result)
            for case in CASES:
                require(not blocked,"; ".join(blocked))
                before=guard(scratch)
                body=make_body(model,prompts,case)
                record={"id":case[0],"kind":case[1],"question":case[2],"request":body,"before":before}
                start=time.monotonic(); deadline_holder[0]=start+150
                message=""; last={}; total=0
                try:
                    with request("/api/chat",body,timeout=150) as response:
                        for line in response:
                            total+=len(line)
                            require(total<=256000,"Streaming output exceeded bound")
                            step=parse_json(line)
                            require(not step.get("error"),"Ollama stream error")
                            message+=step.get("message",{}).get("content","")
                            if step.get("done") is True:
                                last=step; break
                    require(not blocked,"; ".join(blocked))
                    require(bool(last),"No actual done marker")
                    require(last.get("model")==model and type(last.get("eval_count")) is int
                            and last["eval_count"]>0,"No actual generation evidence")
                    record.update({"complete":True,"answer":message,"done_reason":last.get("done_reason"),
                                   "prompt_eval_count":last.get("prompt_eval_count"),"eval_count":last.get("eval_count"),
                                   "eval_duration":last.get("eval_duration"),"load_duration":last.get("load_duration")})
                    if case[1]=="legal":
                        try: record["parsed"]=parse_json(message)
                        except (ValueError,Blocked): record["parsed"]=None
                except Exception as exc:
                    record.update({"complete":False,"answer":message,"error_type":type(exc).__name__})
                finally:
                    deadline_holder[0]=None
                    record["wall_seconds"]=round(time.monotonic()-start,3)
                    record["after"]=snapshot(scratch)
                    result["results"].append(record); save(res_file,result)
                require(record["complete"],"; ".join(blocked) or "Incomplete inference; remaining cases not claimed")
            result["status"]="all_requests_executed_quality_not_graded"
        except Exception as exc:
            result["status"]="blocked_or_incomplete"
            # No raw system exception strings: may contain environment paths.
            result["reason"]="; ".join(blocked) or (str(exc) if type(exc) is Blocked else type(exc).__name__)
        finally:
            stop_watch.set()
            if watch is not None: watch.join(3)
            stop_process(server)
            if log_file is not None: log_file.close()
            result["finished"]=datetime.datetime.now(datetime.timezone.utc).isoformat()
            result["final_snapshot"]=snapshot(scratch)
            result["minimum_headroom"]=min_headroom
            result["peak_swap_used_bytes"]=max(peak_swap[0],result["final_snapshot"]["swap_used"])
            result["max_incidental_swap_bytes"]=MAX_INCIDENTAL_SWAP
            result["inference_count"]=sum(r.get("complete") is True for r in result["results"])
            result["server_terminated"]=server is None or server.poll() is not None
            save(dep_file,dependencies); save(res_file,result)
        # TemporaryDirectory only deletes this job's own runtime/model/files.
    return 0 if result["status"]=="all_requests_executed_quality_not_graded" and result["server_terminated"] else 1

if __name__=="__main__":
    raise SystemExit(main())
