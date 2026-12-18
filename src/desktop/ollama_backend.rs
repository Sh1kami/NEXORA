#![cfg(windows)]

use super::{err, Result, State};
use reqwest::blocking::Client;
use serde_json::{json, Value};
use std::{
    net::TcpListener,
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    },
};

pub const BACKENDS: [&str; 3] = ["CUDA", "Vulkan", "CPU"];

pub fn installed() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs/Ollama/ollama.exe");
    path.is_file().then_some(path)
}

struct Job(HANDLE);
// A Windows job handle is process-wide and may be closed from another thread.
unsafe impl Send for Job {}
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

pub struct Runtime {
    child: Child,
    _job: Job,
    pub endpoint: String,
}

struct ManagedRuntime {
    backend:String,
    model:String,
    runtime:Runtime,
}
static ACTIVE_RUNTIME:std::sync::Mutex<Option<ManagedRuntime>>=std::sync::Mutex::new(None);

pub fn endpoint(path:&PathBuf,backend:&str,model:&str,client:&Client,state:&State)->Result<String>{
    let mut active=ACTIVE_RUNTIME.lock().map_err(err)?;
    if let Some(runtime)=active.as_mut(){
        if runtime.backend==backend&&runtime.model==model&&runtime.runtime.child.try_wait().map_err(err)?.is_none(){
            return Ok(runtime.runtime.endpoint.clone());
        }
    }
    *active=None;
    let runtime=Runtime::start(path,backend,client,state)?;
    let endpoint=runtime.endpoint.clone();
    *active=Some(ManagedRuntime{backend:backend.to_owned(),model:model.to_owned(),runtime});
    Ok(endpoint)
}

pub fn stop(){
    if let Ok(mut active)=ACTIVE_RUNTIME.lock(){*active=None;}
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Runtime {
    pub fn start(path: &PathBuf, backend: &str, client: &Client, state: &State) -> Result<Self> {
        if state.game.load(Ordering::Relaxed) {
            return Err("Локальный тест приостановлен на время GTA".into());
        }
        let socket = TcpListener::bind(("127.0.0.1", 0)).map_err(err)?;
        let address = socket.local_addr().map_err(err)?;
        let endpoint = format!("http://{address}");
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(err(std::io::Error::last_os_error()));
        }
        let job = Job(job);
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
            endpoint,
        };
        if unsafe { AssignProcessToJobObject(runtime._job.0, runtime.child.as_raw_handle().cast()) }
            == 0
        {
            return Err(err(std::io::Error::last_os_error()));
        }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(10) {
            if state.game.load(Ordering::Relaxed) {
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
    path: &PathBuf,
    state: &State,
    model: &str,
    client: &Client,
    probe: &Client,
) -> Result<(&'static str, Vec<Value>)> {
    let mut scores = Vec::new();
    for backend in BACKENDS {
        if state.game.load(Ordering::Relaxed) {
            return Err("GTA запущена. Локальный тест остановлен".into());
        }
        let trial = (|| -> Result<(u128, u128)> {
            let runtime = Runtime::start(path, backend, client, state)?;
            let mut times = [0; 2];
            for time in &mut times {
                if state.game.load(Ordering::Relaxed) {
                    return Err("Локальный ИИ приостановлен на время GTA".into());
                }
                let start = Instant::now();
                let reply:Value=probe.post(format!("{}/api/generate",runtime.endpoint)).json(&json!({
                    "model":model,"prompt":"Reply with the exact word NEXORA","stream":false,"keep_alive":"20s",
                    "options":{"temperature":0,"num_ctx":512,"num_predict":16,"num_thread":4,"num_gpu":if backend=="CPU"{0}else{-1}}
                })).send().and_then(|r|r.error_for_status()).and_then(|r|r.json()).map_err(err)?;
                if reply["done"] != true
                    || !reply["response"]
                        .as_str()
                        .is_some_and(|text| text.contains("NEXORA"))
                {
                    return Err("Модель не прошла контрольный запрос".into());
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
            Ok((times[0], times[1]))
        })();
        if let Ok((cold, warm)) = trial {
            scores.push((backend, cold, warm));
        }
    }
    if state.game.load(Ordering::Relaxed) {
        return Err("GTA запущена. Локальный тест остановлен".into());
    }
    let best = scores
        .iter()
        .min_by_key(|(_, cold, warm)| cold + warm)
        .map(|(backend, _, _)| *backend)
        .ok_or("Ни один backend не завершил оба контрольных запроса")?;
    Ok((
        best,
        scores
            .into_iter()
            .map(|(backend, cold, warm)| json!({"backend":backend,"coldMs":cold,"warmMs":warm}))
            .collect(),
    ))
}
