#![cfg(windows)]

use super::{err, Result, State};
use reqwest::blocking::Client;
use serde_json::{json, Value};
use sha2::{Digest,Sha256};
use std::{
    fs,
    io::{Read,Write},
    net::TcpListener,
    os::windows::{fs::MetadataExt, io::AsRawHandle, process::CommandExt},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, atomic::{AtomicBool, Ordering}},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    },
};
use tauri::Emitter;

pub const BACKENDS: [&str; 3] = ["CUDA", "Vulkan", "CPU"];
static CANCEL_CALIBRATION:AtomicBool=AtomicBool::new(false);
pub fn cancel_calibration(){CANCEL_CALIBRATION.store(true,Ordering::Release);}
const RUNTIME_VERSION: &str = "0.40.22";
const RUNTIME_SIZE: u64 = 1_770_695_005;
const RUNTIME_SHA256: &str = "8c07d3b7cdc20d8d5a5e129b44f2001e1bd55a06623c448ddcfa91673103f0a8";

fn trusted_runtime_url(url:&reqwest::Url)->bool {
    url.scheme()=="https"&&matches!(url.host_str(),Some("github.com"|"release-assets.githubusercontent.com"|"objects.githubusercontent.com"))
        &&url.port().is_none()&&url.username().is_empty()&&url.password().is_none()
}

fn runtime_directory() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Nexora/ai-runtime").join(RUNTIME_VERSION))
}

pub fn model_size(model:&str)->Option<u64> {
    let (family,tag)=model.split_once(':')?;
    if family!="qwen2.5"||!matches!(tag,"1.5b"|"3b"|"7b"|"14b"){return None;}
    let folder=std::env::var_os("OLLAMA_MODELS").map(PathBuf::from).or_else(||std::env::var_os("USERPROFILE").map(|path|PathBuf::from(path).join(".ollama/models")));
    let path=folder?.join("manifests/registry.ollama.ai/library").join(family).join(tag);
    let manifest:serde_json::Value=serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let layers=manifest["layers"].as_array()?;
    Some(layers.iter().filter_map(|layer|layer["size"].as_u64()).fold(manifest["config"]["size"].as_u64().unwrap_or(0),u64::saturating_add))
}

pub fn installed() -> Option<PathBuf> {
    if let Some(path)=runtime_directory().map(|dir|dir.join("ollama.exe")).filter(|path|path.is_file()){return Some(path);}
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs/Ollama/ollama.exe");
    path.is_file().then_some(path)
}

pub fn install(app:&tauri::AppHandle,state:&State)->Result<()> {
    if installed().is_some(){return Ok(());}
    if state.game.load(Ordering::Relaxed){return Err("Закройте GTA перед скачиванием модели".into());}
    let destination=runtime_directory().ok_or("Не удалось определить папку среды Ollama")?;
    let parent=destination.parent().ok_or("Не удалось определить папку среды Ollama")?;
    fs::create_dir_all(parent).map_err(err)?;
    let lock=fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(parent.join("install.lock")).map_err(err)?;
    fs2::FileExt::try_lock_exclusive(&lock).map_err(|_|"Установка среды Ollama уже выполняется")?;
    if installed().is_some(){return Ok(());}
    for entry in fs::read_dir(parent).map_err(err)? {
        let entry=entry.map_err(err)?;
        let name=entry.file_name();
        if name.to_str().and_then(|name|name.strip_prefix("install-")).is_some_and(|id|uuid::Uuid::parse_str(id).is_ok()) {
            let metadata=fs::symlink_metadata(entry.path()).map_err(err)?;
            if metadata.is_dir()&&metadata.file_attributes()&0x400==0 {fs::remove_dir_all(entry.path()).map_err(err)?;}
        }
    }
    if super::assistant::disk_free_gib(parent).is_some_and(|free|free<6){return Err("Для установки Ollama нужно не менее 6 ГБ свободного места".into());}
    let stage=parent.join(format!("install-{}",uuid::Uuid::new_v4()));
    fs::create_dir(&stage).map_err(err)?;
    let result=(||->Result<()> {
        let archive=stage.join("runtime.zip");
        let output=stage.join("runtime");
        fs::create_dir(&output).map_err(err)?;
        let client=Client::builder().connect_timeout(Duration::from_secs(15)).timeout(Duration::from_secs(7200))
            .redirect(reqwest::redirect::Policy::custom(|attempt|{
                let url=attempt.url();
                if attempt.previous().len()<6&&trusted_runtime_url(url){attempt.follow()}else{attempt.error("Untrusted Ollama download redirect")}
            })).build().map_err(err)?;
        let url=format!("https://github.com/ollama/ollama/releases/download/v{RUNTIME_VERSION}/ollama-windows-amd64.zip");
        let mut response=client.get(url).send().and_then(|reply|reply.error_for_status()).map_err(err)?;
        if response.content_length().is_some_and(|length|length!=RUNTIME_SIZE){return Err("Размер архива Ollama не совпадает с проверенным выпуском".into());}
        let mut file=fs::File::create(&archive).map_err(err)?;
        let mut hash=Sha256::new();let mut completed=0_u64;let mut last=Instant::now();let mut buffer=vec![0;256*1024];
        loop {
            if state.game.load(Ordering::Relaxed){return Err("Загрузка прервана после запуска игры".into());}
            let count=response.read(&mut buffer).map_err(err)?;
            if count==0{break;}
            completed+=count as u64;
            if completed>RUNTIME_SIZE{return Err("Размер архива Ollama не совпадает с проверенным выпуском".into());}
            file.write_all(&buffer[..count]).map_err(err)?;hash.update(&buffer[..count]);
            if last.elapsed()>=Duration::from_millis(250){app.emit("nexora-ai-download",json!({"status":"aiDownloadRuntime","completed":completed,"total":RUNTIME_SIZE,"transferred":completed})).map_err(err)?;last=Instant::now();}
        }
        file.sync_all().map_err(err)?;drop(file);
        if completed!=RUNTIME_SIZE||format!("{:x}",hash.finalize())!=RUNTIME_SHA256{return Err("Архив Ollama не прошёл проверку SHA-256".into());}
        app.emit("nexora-ai-download",json!({"status":"aiDownloadExtract","completed":completed,"total":RUNTIME_SIZE,"transferred":completed})).map_err(err)?;
        // The archive matches the pinned official digest. Extract only into the new staging directory.
        let tar=PathBuf::from(std::env::var_os("SystemRoot").ok_or("Не найдена системная папка Windows")?).join("System32/tar.exe");
        let mut child=Command::new(tar).arg("-xf").arg(&archive).arg("-C").arg(&output).creation_flags(0x08000000)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(err)?;
        loop {
            if state.game.load(Ordering::Relaxed){let _=child.kill();let _=child.wait();return Err("Загрузка прервана после запуска игры".into());}
            if let Some(status)=child.try_wait().map_err(err)?{if !status.success(){return Err("Не удалось распаковать среду Ollama".into());}break;}
            std::thread::sleep(Duration::from_millis(100));
        }
        if !output.join("ollama.exe").is_file(){return Err("В архиве отсутствует среда Ollama".into());}
        fs::rename(&output,&destination).map_err(err)?;
        Ok(())
    })();
    let _=fs::remove_dir_all(&stage);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn runtime_download_redirects_require_trusted_https_hosts() {
        for address in ["https://github.com/ollama/ollama/releases/download/v0.40.22/ollama-windows-amd64.zip","https://release-assets.githubusercontent.com/object"] {
            assert!(trusted_runtime_url(&address.parse().unwrap()));
        }
        for address in ["http://github.com/ollama/ollama","https://github.com.evil.test/file","https://user@github.com/file","https://github.com:8443/file"] {
            assert!(!trusted_runtime_url(&address.parse().unwrap()));
        }
    }
}

struct Job(HANDLE);
// A Windows job handle is process-wide and may be closed from another thread.
unsafe impl Send for Job {}
unsafe impl Sync for Job {}
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub struct Runtime {
    child: Child,
    _job: Arc<Job>,
    stop_watch: Arc<AtomicBool>,
    watch: Option<std::thread::JoinHandle<()>>,
    pub endpoint: String,
}

struct ManagedRuntime {
    backend:String,
    model:String,
    runtime:Runtime,
    allow_game:bool,
}
static ACTIVE_RUNTIME:std::sync::Mutex<Option<ManagedRuntime>>=std::sync::Mutex::new(None);

pub fn endpoint(path:&PathBuf,backend:&str,model:&str,client:&Client,state:&State,allow_game:bool)->Result<String>{
    let mut active=ACTIVE_RUNTIME.lock().map_err(err)?;
    if let Some(runtime)=active.as_mut(){
        if runtime.backend==backend&&runtime.model==model&&runtime.allow_game==allow_game&&runtime.runtime.child.try_wait().map_err(err)?.is_none(){
            return Ok(runtime.runtime.endpoint.clone());
        }
    }
    *active=None;
    let runtime=Runtime::start(path,backend,client,state,allow_game,false)?;
    let endpoint=runtime.endpoint.clone();
    *active=Some(ManagedRuntime{backend:backend.to_owned(),model:model.to_owned(),runtime,allow_game});
    Ok(endpoint)
}

pub fn stop(){
    if let Ok(mut active)=ACTIVE_RUNTIME.lock(){*active=None;}
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.stop_watch.store(true, Ordering::Release);
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(watch)=self.watch.take(){let _=watch.join();}
    }
}

impl Runtime {
    pub fn start(path: &PathBuf, backend: &str, client: &Client, state: &State, allow_game:bool,calibration:bool) -> Result<Self> {
        if state.game.load(Ordering::Relaxed)&&(!allow_game||backend!="CPU") {
            return Err("Локальный тест приостановлен на время GTA".into());
        }
        let socket = TcpListener::bind(("127.0.0.1", 0)).map_err(err)?;
        let address = socket.local_addr().map_err(err)?;
        let endpoint = format!("http://{address}");
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(err(std::io::Error::last_os_error()));
        }
        let job = Arc::new(Job(job));
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                std::mem::size_of_val(&limits) as u32,
            )
        } == 0
        {
            return Err(err(std::io::Error::last_os_error()));
        }
        let mut command = Command::new(path);
        command
            .arg("serve")
            .creation_flags(0x08000000)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .env("OLLAMA_HOST", address.to_string())
            .env("OLLAMA_NO_CLOUD", "1")
            .env("OLLAMA_KEEP_ALIVE", "20s")
            .env("OLLAMA_VULKAN", if backend == "Vulkan" { "1" } else { "0" })
            .env("OLLAMA_NUM_PARALLEL", "1")
            .env("HIP_VISIBLE_DEVICES", "-1")
            .env("ROCR_VISIBLE_DEVICES", "-1");
        if backend == "CUDA" {
            command.env_remove("CUDA_VISIBLE_DEVICES");
        } else {
            command.env("CUDA_VISIBLE_DEVICES", "-1");
        }
        drop(socket);
        let child = command.spawn().map_err(err)?;
        let mut runtime = Self {
            child,
            _job: job,
            stop_watch: Arc::new(AtomicBool::new(false)),
            watch: None,
            endpoint,
        };
        if unsafe { AssignProcessToJobObject(runtime._job.0, runtime.child.as_raw_handle().cast()) }
            == 0
        {
            return Err(err(std::io::Error::last_os_error()));
        }
        let job=runtime._job.clone();
        let game=state.game.clone();
        let stop=runtime.stop_watch.clone();
        runtime.watch=Some(std::thread::spawn(move||{
            while !stop.load(Ordering::Acquire) {
                if (game.load(Ordering::Relaxed)&&!allow_game)||(calibration&&CANCEL_CALIBRATION.load(Ordering::Acquire)) {
                    unsafe {TerminateJobObject(job.0,1);}
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }));
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            if state.game.load(Ordering::Relaxed)&&!allow_game {
                return Err("GTA запущена. Локальный тест остановлен".into());
            }
            if runtime.child.try_wait().map_err(err)?.is_some() {
                break;
            }
            if client
                .get(format!("{}/api/version", runtime.endpoint))
                .send()
                .is_ok_and(|reply| reply.status().is_success())
            {
                return Ok(runtime);
            }
            std::thread::sleep(Duration::from_millis(140));
        }
        Err("Ollama не запустился для выбранного backend".into())
    }
}

pub fn benchmark(
    app:&tauri::AppHandle,
    path: &PathBuf,
    state: &State,
    model: &str,
    client: &Client,
    probe: &Client,
) -> Result<(&'static str, Vec<Value>)> {
    CANCEL_CALIBRATION.store(false,Ordering::Release);
    let mut scores = Vec::new();
    for (index,backend) in BACKENDS.into_iter().enumerate() {
        if CANCEL_CALIBRATION.load(Ordering::Acquire){return Err("Подбор вычислительного режима отменён".into());}
        if state.game.load(Ordering::Relaxed) {
            return Err("GTA запущена. Локальный тест остановлен".into());
        }
        let trial = (|| -> Result<(u128, u128, u128, u64, f64, u128)> {
            app.emit("nexora-ai-calibration",json!({"backend":backend,"trial":0,"completed":index*4,"total":12})).map_err(err)?;
            let start = Instant::now();
            let runtime = Runtime::start(path, backend, client, state,false,true)?;
            let runtime_ms = start.elapsed().as_millis();
            let sources = [
                json!({"id":1,"text":"Article 12.1. On weekdays, drivers must park vehicles in the blue lot. The public lot may only be used by service staff. Overnight parking requires a permit."}),
                json!({"id":2,"text":"Article 12.2. On Saturdays and Sundays visitors may use the green lot. Drivers must display a weekend pass. The entrance is located next to the main gate."}),
                json!({"id":3,"text":"Article 13.1. Emergency vehicles may wait in marked areas when attending an incident. Entry to the depot is restricted to authorized personnel."}),
                json!({"id":4,"text":"Article 14.1. The transport office issues parking permits during normal working hours. Applicants must provide their vehicle registration details."}),
            ];
            let input = json!({"question":"Where must a driver park on Tuesday?","language":"en","sources":sources});
            let mut format = super::assistant::selection_format(&sources);
            format["properties"]["quote"]=json!({"type":"string","enum":sources.iter().filter_map(|source|source["text"].as_str()).chain([""]).collect::<Vec<_>>()});
            format["required"]=json!(["source_id","quote"]);
            let mut times = [0; 3];
            let mut generation_ns = 0u64;
            let mut generated_tokens = 0u64;
            for (trial,time) in times.iter_mut().enumerate() {
                if CANCEL_CALIBRATION.load(Ordering::Acquire){return Err("Подбор вычислительного режима отменён".into());}
                app.emit("nexora-ai-calibration",json!({"backend":backend,"trial":trial+1,"completed":index*4+trial+1,"total":12})).map_err(err)?;
                if state.game.load(Ordering::Relaxed) {
                    return Err("Локальный ИИ приостановлен на время GTA".into());
                }
                let start = Instant::now();
                let reply:Value=probe.post(format!("{}/api/chat",runtime.endpoint)).json(&json!({
                    "model":model,"stream":false,"keep_alive":"90s","format":format,
                    "messages":[{"role":"system","content":"Select the quoted rule that directly answers the question. Return its source_id and the entire selected text in quote, verbatim. If none answers, return source_id 0 and an empty quote. Do not invent anything."},{"role":"user","content":input.to_string()}],
                    "options":{"temperature":0,"num_ctx":4096,"num_predict":160,"num_thread":2,"num_gpu":if backend=="CPU"{0}else{-1}}
                })).send().and_then(|r|r.error_for_status()).and_then(|r|r.json()).map_err(err)?;
                let decoded:Value=serde_json::from_str(reply["message"]["content"].as_str().unwrap_or("")).map_err(err)?;
                if reply["done"] != true || decoded["source_id"]!=1 || decoded["quote"]!=sources[0]["text"] || !super::assistant::verified_extract(&decoded,&sources,"Where must a driver park on Tuesday?")
                    .is_some_and(|(quote,id)|id==1&&quote.contains("blue lot")) {
                    return Err("Модель не прошла контрольный запрос".into());
                }
                if trial>0{
                    generation_ns=generation_ns.saturating_add(reply["eval_duration"].as_u64().unwrap_or(0));
                    generated_tokens=generated_tokens.saturating_add(reply["eval_count"].as_u64().unwrap_or(0));
                }
                *time = start.elapsed().as_millis();
            }
            let ps: Value = client
                .get(format!("{}/api/ps", runtime.endpoint))
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.json())
                .map_err(err)?;
            let vram = ps["models"]
                .as_array()
                .and_then(|rows| rows.iter().find(|row| row["name"] == model))
                .and_then(|row| row["size_vram"].as_u64())
                .ok_or("Ollama не подтвердил загрузку модели")?;
            if (backend == "CPU") != (vram == 0) {
                return Err("Выбранный режим не подтверждён использованием VRAM".into());
            }
            if generation_ns==0||generated_tokens<30{return Err("Недостаточно данных для оценки скорости генерации".into());}
            let tok_s=generated_tokens as f64*1e9/generation_ns as f64;
            // Estimate one cold and two follow-up answers of typical length using actual token throughput.
            let warm=(times[1]+times[2])/2;
            let warm_generation=(generation_ns/2/1_000_000) as u128;
            let projected_generation=(128_000.0/tok_s).ceil() as u128;
            let score=runtime_ms+times[0].saturating_sub(warm_generation)+2*warm.saturating_sub(warm_generation)+3*projected_generation;
            Ok((runtime_ms, times[0], warm, vram, tok_s, score))
        })();
        if let Ok((runtime, cold, warm, vram, tok_s, score)) = trial {
            scores.push((backend, runtime, cold, warm, vram, tok_s, score));
        }
    }
    if CANCEL_CALIBRATION.load(Ordering::Acquire){return Err("Подбор вычислительного режима отменён".into());}
    if state.game.load(Ordering::Relaxed) {
        return Err("GTA запущена. Локальный тест остановлен".into());
    }
    let best = scores
        .iter()
        .min_by_key(|(_, _, _, _, _, _, score)| *score)
        .map(|(backend, _, _, _, _, _, _)| *backend)
        .ok_or("Ни один backend не прошёл контрольные запросы")?;
    Ok((
        best,
        scores
            .into_iter()
            .map(|(backend, runtime, cold, warm, vram, tok_s, score)| json!({"backend":backend,"runtimeMs":runtime,"coldMs":cold,"warmMs":warm,"vramBytes":vram,"tokensPerSecond":tok_s,"scoreMs":score}))
            .collect(),
    ))
}
