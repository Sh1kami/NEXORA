use super::{Result, State, blocking, err};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Mutex, atomic::{AtomicU64,Ordering}},
    time::{Duration, Instant},
};
use tauri::Emitter;

const VERSION: &str = "b5907";
const RUNTIME_SIZE: u64 = 9_168_428;
const MODEL_SIZE: u64 = 59_707_625;
const MAX_AUDIO: usize = 44 + 16_000 * 2 * 120;
static VOICE_JOB: Mutex<()> = Mutex::new(());
static TTS_GENERATION: AtomicU64 = AtomicU64::new(0);

#[cfg(windows)]
fn windows_voice(locale:&str,text:Option<&str>)->Result<bool>{
    use std::{os::windows::process::CommandExt,process::{Command,Stdio}};
    if !matches!(locale,"ru"|"uk"|"en"|"kk")||text.is_some_and(|value|value.trim().is_empty()||value.chars().count()>3000){
        return Err("Проверьте текст и язык озвучки".into());
    }
    let generation=text.map(|_|TTS_GENERATION.fetch_add(1,Ordering::AcqRel)+1);
    let powershell=PathBuf::from(std::env::var_os("WINDIR").ok_or("Windows недоступна")?)
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let script=r#"$ErrorActionPreference='Stop'
[Console]::InputEncoding=[Text.UTF8Encoding]::new($false)
$data=ConvertFrom-Json ([Console]::In.ReadToEnd())
Add-Type -AssemblyName System.Speech
$speaker=New-Object System.Speech.Synthesis.SpeechSynthesizer
try {
  $voice=$speaker.GetInstalledVoices() | Where-Object {$_.Enabled -and $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq $data.locale} | Select-Object -First 1
  if (!$voice) { exit 2 }
  if ($data.text) { $speaker.SelectVoice($voice.VoiceInfo.Name); $speaker.Speak([string]$data.text) }
} finally { $speaker.Dispose() }"#;
    let mut child=Command::new(powershell).args(["-NoProfile","-NonInteractive","-Command",script])
        .creation_flags(0x08000000).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(err)?;
    if let Some(mut input)=child.stdin.take(){
        if let Err(error)=input.write_all(&serde_json::to_vec(&json!({"locale":locale,"text":text})).map_err(err)?){
            let _=child.kill();let _=child.wait();return Err(err(error));
        }
    }
    let until=Instant::now()+Duration::from_secs(if text.is_some(){240}else{10});
    loop{
        if generation.is_some_and(|value|TTS_GENERATION.load(Ordering::Acquire)!=value){let _=child.kill();let _=child.wait();return Ok(true);}
        if let Some(status)=child.try_wait().map_err(err)?{
            return if status.success(){Ok(true)}else if status.code()==Some(2){Ok(false)}else{Err("Не удалось запустить голос Windows".into())};
        }
        if Instant::now()>=until{let _=child.kill();let _=child.wait();return Err("Истекло время озвучки".into());}
        std::thread::sleep(Duration::from_millis(80));
    }
}

fn engine(path: &Path) -> Result<PathBuf> {
    if let Ok(exe)=std::env::current_exe(){
        if let Some(root)=exe.parent(){
            let bundled=root.join("voice").join(VERSION);
            if installed(&bundled){return Ok(bundled);}
        }
    }
    Ok(path
        .parent()
        .ok_or("Не найдена папка данных NEXORA")?
        .join("voice")
        .join(VERSION))
}

fn installed(dir: &Path) -> bool {
    dir.join("Release/whisper-cli.exe").is_file()
        && fs::metadata(dir.join("model.bin")).is_ok_and(|data| data.len() == MODEL_SIZE)
}

fn valid_wav(bytes: &[u8]) -> bool {
    if !(44 + 3200..=MAX_AUDIO).contains(&bytes.len()) {
        return false;
    }
    let read = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or_default());
    &bytes[..4] == b"RIFF"
        && &bytes[8..12] == b"WAVE"
        && &bytes[12..16] == b"fmt "
        && &bytes[36..40] == b"data"
        && read(4) as usize == bytes.len() - 8
        && read(16) == 16
        && read(20) == 0x00010001
        && read(24) == 16000
        && read(28) == 32000
        && read(32) == 0x00100002
        && read(40) as usize == bytes.len() - 44
        && (bytes.len() - 44) % 2 == 0
}

pub(super) fn correct_game_speech(text:&str)->String {
    let mut result=String::new();
    let mut word=String::new();
    let flush=|word:&mut String,result:&mut String|{
        let lower=word.to_lowercase();
        let replacement=match lower.as_str(){
            "гостник"=>"госник",
            "гостника"=>"госника",
            "гостникам"=>"госникам",
            "гостники"=>"госники",
            "кефать"|"кефить"|"кафеть"|"кефеть"=>"кафать",
            "кефнули"|"кафнули"=>"кафнули",
            _=>word.as_str(),
        };
        if word.chars().next().is_some_and(char::is_uppercase)&&replacement!=word.as_str(){
            let mut letters=replacement.chars();
            if let Some(first)=letters.next(){result.extend(first.to_uppercase());result.extend(letters);}
        }else{result.push_str(replacement);}
        word.clear();
    };
    for c in text.chars(){if c.is_alphabetic(){word.push(c);}else{flush(&mut word,&mut result);result.push(c);}}
    flush(&mut word,&mut result);
    result
}

fn trusted(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && matches!(
            url.host_str(),
            Some(
                "github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
                    | "huggingface.co"
                    | "us.aws.cdn.hf.co"
                    | "eu.aws.cdn.hf.co"
                    | "cas-bridge.xethub.hf.co"
                    | "cdn-lfs.huggingface.co"
                    | "cdn-lfs-us-1.hf.co"
                    | "cdn-lfs-eu-1.hf.co"
            )
        )
}

#[cfg(windows)]
fn download(
    app: &tauri::AppHandle,
    state: &State,
    client: &reqwest::blocking::Client,
    url: &str,
    path: &Path,
    size: u64,
    sha: &str,
    offset: u64,
) -> Result<()> {
    if !trusted(&url.parse().map_err(err)?) {
        return Err("Недоверенный адрес голосовой модели".into());
    }
    let mut response = client
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(err)?;
    if response
        .content_length()
        .is_some_and(|length| length != size)
    {
        return Err("Размер файла голосового ввода не совпадает".into());
    }
    let mut file = fs::File::create(path).map_err(err)?;
    let mut digest = Sha256::new();
    let mut count = 0_u64;
    let mut last = Instant::now();
    let mut buffer = vec![0; 128 * 1024];
    loop {
        if state.game.load(Ordering::Relaxed) {
            return Err("Загрузка прервана после запуска игры".into());
        }
        let n = response.read(&mut buffer).map_err(err)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        if count > size {
            return Err("Размер файла голосового ввода не совпадает".into());
        }
        digest.update(&buffer[..n]);
        file.write_all(&buffer[..n]).map_err(err)?;
        if last.elapsed() >= Duration::from_millis(250) {
            app.emit(
                "nexora-voice-download",
                json!({"completed":offset+count,"total":RUNTIME_SIZE+MODEL_SIZE}),
            )
            .map_err(err)?;
            last = Instant::now();
        }
    }
    file.sync_all().map_err(err)?;
    if count != size || format!("{:x}", digest.finalize()) != sha {
        return Err("Файл голосового ввода не прошёл проверку SHA-256".into());
    }
    Ok(())
}

#[cfg(windows)]
fn install(app: &tauri::AppHandle, state: &State, dir: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    if installed(dir) {
        return Ok(());
    }
    if state.game.load(Ordering::Relaxed) {
        return Err("Закройте GTA перед скачиванием модели".into());
    }
    let parent = dir.parent().ok_or("Не найдена папка голосового ввода")?;
    fs::create_dir_all(parent).map_err(err)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(parent.join("install.lock"))
        .map_err(err)?;
    fs2::FileExt::try_lock_exclusive(&lock)
        .map_err(|_| "Установка голосового ввода уже выполняется")?;
    if installed(dir) {
        return Ok(());
    }
    if fs2::available_space(parent).map_err(err)? < 200_000_000 {
        return Err("Недостаточно места для голосового ввода".into());
    }
    let stage = parent.join(format!("install-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&stage).map_err(err)?;
    let result = (|| -> Result<()> {
        let archive = stage.join("runtime.zip");
        let output = stage.join("engine");
        fs::create_dir(&output).map_err(err)?;
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(600))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() < 6 && trusted(attempt.url()) {
                    attempt.follow()
                } else {
                    attempt.error("Untrusted speech asset redirect")
                }
            }))
            .build()
            .map_err(err)?;
        download(
            app,
            state,
            &client,
            "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip",
            &archive,
            RUNTIME_SIZE,
            "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b",
            0,
        )?;
        download(
            app,
            state,
            &client,
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base-q5_1.bin",
            &output.join("model.bin"),
            MODEL_SIZE,
            "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898",
            RUNTIME_SIZE,
        )?;
        let tar = PathBuf::from(
            std::env::var_os("SystemRoot").ok_or("Не найдена системная папка Windows")?,
        )
        .join("System32/tar.exe");
        let status = std::process::Command::new(tar)
            .arg("-xf")
            .arg(&archive)
            .arg("-C")
            .arg(&output)
            .creation_flags(0x08000000)
            .status()
            .map_err(err)?;
        if !status.success() || !installed(&output) {
            return Err("Не удалось установить голосовой ввод".into());
        }
        fs::rename(output, dir).map_err(err)?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(stage);
    result
}

#[cfg(windows)]
fn transcribe(state: &State, dir: &Path, wav: &str) -> Result<String> {
    use std::os::windows::process::CommandExt;
    if !installed(dir) {
        return Err("Сначала установите голосовой ввод".into());
    }
    if wav.len() > MAX_AUDIO.div_ceil(3) * 4 {
        return Err("Запись слишком длинная".into());
    }
    let bytes = STANDARD.decode(wav).map_err(err)?;
    if !valid_wav(&bytes) {
        return Err("Не удалось прочитать запись голоса".into());
    }
    let recordings=state.path.parent().ok_or("Не найдена папка данных NEXORA")?.join("voice-recordings");
    fs::create_dir_all(&recordings).map_err(err)?;
    let temp = recordings.join(format!("recording-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&temp).map_err(err)?;
    let result = (|| -> Result<String> {
        let input = temp.join("voice.wav");
        let output = temp.join("text");
        fs::write(&input, &bytes).map_err(err)?;
        let threads = if state.game.load(Ordering::Relaxed) {
            "1"
        } else {
            "2"
        };
        let mut child = std::process::Command::new(dir.join("Release/whisper-cli.exe"))
            .arg("-m")
            .arg(dir.join("model.bin"))
            .arg("-f")
            .arg(&input)
            .args([
                "-l", "auto", "-t", threads, "-ng", "-nt", "-np", "-otxt", "-of",
            ])
            .arg(&output)
            .creation_flags(0x08000000)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(err)?;
        let until = Instant::now() + Duration::from_secs(240);
        loop {
            if Instant::now() > until {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Истекло время распознавания голоса".into());
            }
            if let Some(status) = child.try_wait().map_err(err)? {
                if !status.success() {
                    return Err("Не удалось распознать голос".into());
                }
                break;
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        let text = fs::read_to_string(output.with_extension("txt")).map_err(err)?;
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return Err("Речь не распознана. Попробуйте ещё раз".into());
        }
        Ok(correct_game_speech(&text).chars().take(1500).collect())
    })();
    let _ = fs::remove_dir_all(temp);
    result
}

#[tauri::command]
pub async fn speech(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    state: tauri::State<'_, State>,
    name: String,
    data: Value,
) -> Result<Value> {
    if !matches!(window.label(),"main"|"assistant") {
        return Err("Голосовой ввод доступен в NEXORA AI".into());
    }
    let state = state.inner().clone();
    blocking(move||{
        #[cfg(windows)]
        match name.as_str(){
            "voice_status"=>return Ok(json!({"available":windows_voice(data["locale"].as_str().unwrap_or("ru"),None)?})),
            "speak"=>{
                let available=windows_voice(data["locale"].as_str().unwrap_or("ru"),Some(data["text"].as_str().ok_or("Проверьте текст озвучки")?))?;
                return if available{Ok(Value::Null)}else{Err("Для выбранного языка не установлен голос Windows".into())};
            },
            "cancel_speak"=>{TTS_GENERATION.fetch_add(1,Ordering::AcqRel);return Ok(Value::Null);},
            "voice_settings"=>{super::assistant::open_browser("ms-settings:speech")?;return Ok(Value::Null);},
            _=>{}
        }
        let dir=engine(&state.path)?;
        if name=="status"{return Ok(json!({"installed":installed(&dir),"size":RUNTIME_SIZE+MODEL_SIZE}));}
        let _job=VOICE_JOB.try_lock().map_err(|_|"Голосовой ввод уже занят")?;
        #[cfg(windows)]
        match name.as_str(){
            "install"=>{install(&app,&state,&dir)?;return Ok(json!({"installed":true}));},
            "transcribe"=>return Ok(json!({"text":transcribe(&state,&dir,data["wav"].as_str().ok_or("Не удалось прочитать запись голоса")?)?})),
            _=>{}
        }
        Err("Голосовой ввод недоступен".into())
    }).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corrects_known_roleplay_slang_without_replacing_unrelated_words(){
        assert_eq!(correct_game_speech("Гостник может меня кефать? Кафе рядом."),"Госник может меня кафать? Кафе рядом.");
    }
    #[test]
    fn accepts_only_bounded_mono_pcm_wav() {
        let mut bytes = vec![0; 44 + 3200];
        bytes[..4].copy_from_slice(b"RIFF");
        bytes[8..16].copy_from_slice(b"WAVEfmt ");
        bytes[36..40].copy_from_slice(b"data");
        for (offset, value) in [
            (4, 3236_u32),
            (16, 16),
            (20, 0x00010001),
            (24, 16000),
            (28, 32000),
            (32, 0x00100002),
            (40, 3200),
        ] {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        assert!(valid_wav(&bytes));
        bytes[24] = 0;
        assert!(!valid_wav(&bytes));
        assert!(!valid_wav(&bytes[..43]));
    }
}
