use super::{Result, State, blocking, err};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Mutex, atomic::Ordering},
    time::{Duration, Instant},
};
use tauri::Emitter;

const VERSION: &str = "b5907";
const RUNTIME_SIZE: u64 = 9_168_428;
const MODEL_SIZE: u64 = 59_707_625;
const MAX_AUDIO: usize = 44 + 16_000 * 2 * 120;
static VOICE_JOB: Mutex<()> = Mutex::new(());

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

// Keep the model transcript intact. Suggestions never change legal references,
// and must be explicitly applied by the user before sending.
fn suggest_game_speech(text:&str)->Option<String>{
    let candidate=correct_game_speech(text)
        .replace("мне госняка фэйт","меня госник кафает")
        .replace("Мне госняка фэйт","Меня госник кафает");
    (candidate!=text).then_some(candidate)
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
            .arg(&output);
        // b5907 supports an initial vocabulary prompt. The short Russian RP context
        // biases decoding but never hardcodes an article number or an answer.
        if locale == "ru" {
            command.args(["--prompt", "Majestic RP, госник, кафает, кафнуть, наручники, статик, УК, ДК, НРП, метагейминг."]);
        }
        let mut child = command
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
fn transcribe(state: &State, dir: &Path, wav: &str, locale: &str) -> Result<String> {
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
        let mut command = std::process::Command::new(dir.join("Release/whisper-cli.exe"));
        let model=dir.join("model.bin");
        // b5907's Windows CLI argv uses the system code page, not necessarily UTF-8.
        // Its @response-file parser passes argument bytes through unchanged. Use it
        // with ASCII filenames (and a same-volume hardlink for a non-ASCII model
        // path when possible) so Cyrillic vocabulary always reaches the tokenizer
        // in UTF-8. No new model or audio is downloaded or copied.
        let prompted=if locale=="ru"{
            let model_arg=model.to_str().filter(|text|text.is_ascii()).map(str::to_owned)
                .or_else(||fs::hard_link(&model,temp.join("model.bin")).ok().map(|_|"model.bin".to_owned()));
            if let Some(model_arg)=model_arg{
                let args=format!("-m\n{model_arg}\n-f\nvoice.wav\n-l\nauto\n-t\n{threads}\n-ng\n-nt\n-np\n-otxt\n-of\ntext\n--prompt\nMajestic RP, госник, кафает, кафнуть, наручники, статик, УК, ДК, НРП, метагейминг.\n");
                if fs::write(temp.join("args.txt"),args.as_bytes()).is_ok(){
                    command.current_dir(&temp).arg("@args.txt");true
                }else{false}
            }else{false}
        }else{false};
        if !prompted{
            // Preserve the original multilingual recognition path if the optional
            // prompt cannot be safely prepared (e.g. a non-ASCII cross-volume path).
            command.arg("-m").arg(&model).arg("-f").arg(&input)
                .args(["-l","auto","-t",threads,"-ng","-nt","-np","-otxt","-of"]).arg(&output);
        }
        let mut child = command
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
        Ok(text.chars().take(1500).collect())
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
        let dir=engine(&state.path)?;
        if name=="status"{return Ok(json!({"installed":installed(&dir),"size":RUNTIME_SIZE+MODEL_SIZE}));}
        let _job=VOICE_JOB.try_lock().map_err(|_|"Голосовой ввод уже занят")?;
        #[cfg(windows)]
        match name.as_str(){
            "install"=>{install(&app,&state,&dir)?;return Ok(json!({"installed":true}));},
            "transcribe"=>{
                let text=transcribe(&state,&dir,data["wav"].as_str().ok_or("Не удалось прочитать запись голоса")?,data["locale"].as_str().unwrap_or(""))?;
                let suggestion=suggest_game_speech(&text);
                return Ok(json!({"text":text,"suggestion":suggestion}));
            },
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
    fn suggests_rp_slang_without_changing_legal_reference(){
        let raw="Что делать если мне госняка фэйт по 12-й ука? Хотя я просто рубил деревья";
        assert_eq!(suggest_game_speech(raw).as_deref(),Some("Что делать если меня госник кафает по 12-й ука? Хотя я просто рубил деревья"));
        assert_eq!(suggest_game_speech("УК 12.3, ДК 2.2, кафе и фэйт"),None);
        assert_eq!(suggest_game_speech("Гостник может меня кефать? Кафе рядом.").as_deref(),Some("Госник может меня кафать? Кафе рядом."));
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
