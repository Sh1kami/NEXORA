use super::{blocking, err, open, setting, Result, State};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    io::Cursor,
    sync::{atomic::Ordering, Mutex},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use windows::{
    Globalization::Language,
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, StretchBlt, GetMonitorInfoW, MonitorFromWindow, MONITORINFO,
        MONITOR_DEFAULTTONULL, BITMAPINFO, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
    },
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::{
        Input::KeyboardAndMouse::GetAsyncKeyState,
        WindowsAndMessaging::{
            GetForegroundWindow, GetSystemMetrics, GetWindowThreadProcessId, SM_CXVIRTUALSCREEN,
            SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
        },
    },
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
struct Region {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
struct Slot {
    account: String,
    region: Region,
    track: bool,
}
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct Config {
    slots: Vec<Slot>,
    interval: u64,
    max_delta: i64,
    delivery: bool,
    #[serde(default)]
    report_region: Option<Region>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            interval: 3,
            max_delta: 1_000_000,
            delivery: false,
            report_region: None,
        }
    }
}
static STATUS: Mutex<Option<Value>> = Mutex::new(None);

fn virtual_screen() -> Region {
    unsafe {
        Region {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            width: GetSystemMetrics(SM_CXVIRTUALSCREEN).max(0) as u32,
            height: GetSystemMetrics(SM_CYVIRTUALSCREEN).max(0) as u32,
        }
    }
}

fn foreground_monitor() -> Option<Region> {
    unsafe {
        let monitor = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONULL);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let r = info.rcMonitor;
        Some(Region { x: r.left, y: r.top, width: (r.right-r.left) as u32, height: (r.bottom-r.top) as u32 })
    }
}

fn centered_report(monitor: Region) -> Region {
    let width = (monitor.height * 45 / 100).min(monitor.width).min(1920);
    let height = (monitor.height * 52 / 100).min(1600);
    Region { x: monitor.x + ((monitor.width-width)/2) as i32,
        y: monitor.y + ((monitor.height-height)/2) as i32, width, height }
}

fn contains(parent: Region, region: Region) -> bool {
    region.width > 0
        && region.height > 0
        && region.x >= parent.x
        && region.y >= parent.y
        && i64::from(region.x) + i64::from(region.width)
            <= i64::from(parent.x) + i64::from(parent.width)
        && i64::from(region.y) + i64::from(region.height)
            <= i64::from(parent.y) + i64::from(parent.height)
}

fn capture(region: Region, width: u32, height: u32) -> Result<Vec<u8>> {
    if !contains(virtual_screen(), region)
        || width == 0
        || height == 0
        || width > 2048
        || height > 2048
    {
        return Err("Выбранная область экрана недоступна".into());
    }
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return Err("Не удалось прочитать экран".into());
        }
        let dc = CreateCompatibleDC(screen);
        if dc.is_null() {
            ReleaseDC(std::ptr::null_mut(), screen);
            return Err("Не удалось создать буфер экрана".into());
        }
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = std::mem::size_of_val(&info.bmiHeader) as u32;
        info.bmiHeader.biWidth = width as i32;
        info.bmiHeader.biHeight = -(height as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut pixels = std::ptr::null_mut();
        let dib = CreateDIBSection(
            dc,
            &info,
            DIB_RGB_COLORS,
            &mut pixels,
            std::ptr::null_mut(),
            0,
        );
        if dib.is_null() || pixels.is_null() {
            if !dib.is_null() {
                DeleteObject(dib);
            }
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            return Err("Не удалось создать изображение экрана".into());
        }
        let previous = SelectObject(dc, dib);
        if previous.is_null() || previous as isize == -1 {
            DeleteObject(dib);
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), screen);
            return Err("Не удалось подготовить буфер экрана".into());
        }
        let ok = if width == region.width && height == region.height {
            BitBlt(
                dc,
                0,
                0,
                width as i32,
                height as i32,
                screen,
                region.x,
                region.y,
                SRCCOPY,
            )
        } else {
            StretchBlt(
                dc,
                0,
                0,
                width as i32,
                height as i32,
                screen,
                region.x,
                region.y,
                region.width as i32,
                region.height as i32,
                SRCCOPY,
            )
        };
        let bytes = if ok != 0 {
            Some(
                std::slice::from_raw_parts(
                    pixels.cast::<u8>(),
                    width as usize * height as usize * 4,
                )
                .to_vec(),
            )
        } else {
            None
        };
        SelectObject(dc, previous);
        DeleteObject(dib);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        bytes.ok_or("Чтение экрана недоступно в этом режиме игры".into())
    }
}

fn parse_balance(text: &str) -> Option<i64> {
    let text = text
        .trim()
        .trim_start_matches('$')
        .trim_end_matches('$')
        .trim();
    if text.is_empty() || text.contains(['\n', '\r']) {
        return None;
    }
    let normalized = text.replace([',', '.', '\u{a0}', '\u{202f}'], " ");
    let groups: Vec<_> = normalized.split_whitespace().collect();
    if groups.is_empty()
        || groups
            .iter()
            .any(|group| !group.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }
    if groups.len() > 1 && (groups[0].len() > 3 || groups[1..].iter().any(|group| group.len() != 3))
    {
        return None;
    }
    groups.concat().parse::<i64>().ok()
}

fn recognize_rows(
    engine: &OcrEngine,
    bytes: &[u8],
    width: u32,
    height: u32,
) -> Result<Vec<String>> {
    let writer = DataWriter::new().map_err(err)?;
    writer.WriteBytes(bytes).map_err(err)?;
    let buffer = writer.DetachBuffer().map_err(err)?;
    let image = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &buffer,
        BitmapPixelFormat::Bgra8,
        width as i32,
        height as i32,
        BitmapAlphaMode::Ignore,
    )
    .map_err(err)?;
    let operation = engine.RecognizeAsync(&image).map_err(err)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while operation.Status().map_err(err)?.0 == 0 {
        if Instant::now() >= deadline {
            let _ = operation.Cancel();
            return Err("Распознавание заняло слишком много времени".into());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let result = operation.GetResults().map_err(err)?;
    let lines = result.Lines().map_err(err)?;
    let mut words = Vec::new();
    for index in 0..lines.Size().map_err(err)? {
        let line = lines.GetAt(index).map_err(err)?;
        let items = line.Words().map_err(err)?;
        for index in 0..items.Size().map_err(err)? {
            let word = items.GetAt(index).map_err(err)?;
            let rect = word.BoundingRect().map_err(err)?;
            words.push((
                rect.X,
                rect.Y + rect.Height * 0.5,
                rect.Height,
                word.Text().map_err(err)?.to_string_lossy(),
            ));
        }
    }
    words.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut rows: Vec<Vec<(f32, f32, f32, String)>> = Vec::new();
    for word in words {
        if let Some(row) = rows
            .last_mut()
            .filter(|row| (row[0].1 - word.1).abs() <= row[0].2.max(word.2) * 0.55)
        {
            row.push(word);
        } else {
            rows.push(vec![word]);
        }
    }
    Ok(rows
        .into_iter()
        .map(|mut line| {
            line.sort_by(|a, b| a.0.total_cmp(&b.0));
            line.into_iter()
                .map(|word| word.3)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect())
}

fn read_rows(engine: &OcrEngine, region: Region) -> Result<Vec<String>> {
    image_rows(engine, &region_image(region)?, 3.0)
}

fn read_balance(engine: &OcrEngine, region: Region) -> Result<Option<i64>> {
    let rows = read_rows(engine, region)?;
    Ok(if rows.len() == 1 {
        parse_balance(&rows[0])
    } else {
        None
    })
}

fn thousandths(line: &str) -> Option<i64> {
    let start = line.find(|c: char| c.is_ascii_digit())?;
    let value: String = line[start..]
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
        .collect();
    let normalized = value.replace(',', ".");
    let (whole, fraction) = normalized.split_once('.').unwrap_or((&normalized, ""));
    if fraction.len() > 3 || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let integer = whole.parse::<i64>().ok()?.checked_mul(1000)?;
    let decimal = if fraction.is_empty() {
        0
    } else {
        fraction
            .parse::<i64>()
            .ok()?
            .checked_mul(10_i64.pow((3 - fraction.len()) as u32))?
    };
    integer.checked_add(decimal)
}

fn trip_time(line: &str) -> Option<i64> {
    let line=line.trim().strip_prefix("время").unwrap_or(line.trim()).trim_start_matches([':', '.', ' ']);
    let mut number = String::new();
    let mut total = 0_i64;
    let mut previous_unit=86401;
    for letter in line.chars() {
        if letter.is_ascii_digit() {
            number.push(letter);
            continue;
        }
        if letter.is_whitespace() {
            continue;
        }
        let unit = match letter {
            'ч' | 'h' => 3600,
            'м' | 'm' => 60,
            'с' | 'c' | 's' => 1,
            _ => return None,
        };
        if unit>=previous_unit || number.is_empty(){return None;}
        let value=number.parse::<i64>().ok()?;
        if previous_unit!=86401 && value>=previous_unit/unit{return None;}
        total = total.checked_add(value.checked_mul(unit)?)?;
        previous_unit=unit;
        number.clear();
    }
    (previous_unit!=86401 && number.is_empty())
        .then_some(total)
        .filter(|value| *value > 0 && *value <= 86400)
}

fn parse_report(rows: &[String]) -> Option<nexora::TripReport> {
    let lower: Vec<_> = rows.iter().map(|row| row.to_lowercase()).collect();
    if !lower
        .iter()
        .any(|row| row.contains("заказ") && row.contains("доставлен"))
    {
        return None;
    }
    let distance = lower.iter().find(|row| row.contains("пробег"))?;
    let distance_m = thousandths(distance).filter(|value| *value > 0 && *value <= 10_000_000)?;
    let duration_s = lower
        .iter()
        .filter(|row| row.contains("время"))
        .find_map(|row| trip_time(row))?;
    let fuel_ml = lower
        .iter()
        .find(|row| row.contains("топливо"))
        .and_then(|row| thousandths(row));
    let total = lower.iter().find(|row| row.contains("всего"))?;
    let payout = parse_balance(total.rsplit_once('$')?.1)?;
    let cargo = rows
        .iter()
        .find(|row| {
            let line = row.to_lowercase();
            line.contains("груз") && line.contains("доставлен")
        })
        .map(|row| row.chars().take(128).collect())
        .unwrap_or_default();
    Some(nexora::TripReport {
        distance_m,
        duration_s,
        fuel_ml,
        payout,
        cargo,
    })
}

fn create_engine() -> windows::core::Result<OcrEngine> {
    Language::CreateLanguage(&"ru-RU".into())
        .and_then(|language| OcrEngine::TryCreateFromLanguage(&language))
        .or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages())
}

fn image_rows(engine: &OcrEngine, image: &image::DynamicImage, scale: f64) -> Result<Vec<String>> {
    let factor = scale.min(2048.0 / f64::from(image.width().max(image.height())));
    let resized = image
        .resize_exact(
            (f64::from(image.width()) * factor).round().max(1.0) as u32,
            (f64::from(image.height()) * factor).round().max(1.0) as u32,
            image::imageops::FilterType::Lanczos3,
        )
        .to_rgba8();
    let (width, height) = resized.dimensions();
    let mut pixels = resized.into_raw();
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    recognize_rows(engine, &pixels, width, height)
}

fn field_text(engine:&OcrEngine,image:&image::DynamicImage,bounds:[f64;4])->Result<Vec<String>>{
    let [x,y,w,h]=bounds;
    let crop=image.crop_imm((x*f64::from(image.width())) as u32,(y*f64::from(image.height())) as u32,
        (w*f64::from(image.width())).round().max(1.0) as u32,(h*f64::from(image.height())).round().max(1.0) as u32).to_rgba8();
    let intensity=|pixel:&image::Rgba<u8>|pixel[0].max(pixel[1]).max(pixel[2]);
    let maximum=crop.pixels().map(intensity).max().unwrap_or(0);
    let threshold=maximum.max(80)/2;
    let (mut left,mut top,mut right,mut bottom)=(crop.width(),crop.height(),0,0);
    for (x,y,pixel) in crop.enumerate_pixels(){
        if intensity(pixel)>=threshold{left=left.min(x);top=top.min(y);right=right.max(x);bottom=bottom.max(y);}
    }
    if left>right||top>bottom{return Ok(Vec::new());}
    let tight=image::imageops::crop_imm(&crop,left,top,right-left+1,bottom-top+1).to_image();
    let factor=38.0/f64::from(tight.height());
    let resized=image::imageops::resize(&tight,(f64::from(tight.width())*factor).round() as u32,38,image::imageops::FilterType::Lanczos3);
    let mut output=Vec::new();
    for mode in 0..3 {
        let background=if mode==0{15}else{255};
        let padded=image::RgbaImage::from_fn(resized.width()+32,resized.height()+28,|x,y|{
            if x<16||y<14||x>=resized.width()+16||y>=resized.height()+14{return image::Rgba([background,background,background,255]);}
            let pixel=resized.get_pixel(x-16,y-14);
            let value=intensity(pixel);
            if mode==0 {
                image::Rgba([value,value,value,255])
            }else if mode==1 {
                let normalized=(u32::from(value.saturating_sub(35))*255/u32::from(maximum.saturating_sub(35).max(1))).min(255) as u8;
                let inverted=255-normalized;
                image::Rgba([inverted,inverted,inverted,255])
            }else{
                let binary=if value>=threshold{0}else{255};
                image::Rgba([binary,binary,binary,255])
            }
        });
        let text=image_rows(engine,&image::DynamicImage::ImageRgba8(padded),1.0)?.join(" ");
        if !text.is_empty()&&!output.contains(&text){output.push(text);}
    }
    Ok(output)
}

fn confirmed_field<T:Eq>(texts:&[String],parse:impl Fn(&str)->Option<T>)->Option<T>{
    let mut values=texts.iter().filter_map(|text|parse(text));
    let first=values.next()?;
    values.all(|value|value==first).then_some(first)
}

fn report_payout(text:&str)->Option<i64>{
    let text=text.trim().trim_start_matches('+').trim();
    let amount=text.strip_prefix(['$','S','s'])?;
    parse_balance(amount)
}

fn report_distance(line:&str)->Option<i64>{
    if let Some(value)=thousandths(line){return (1..=10_000_000).contains(&value).then_some(value);}
    // Correct the known single-glyph 8/В confusion only in the distance field.
    let text=line.to_lowercase();
    let value=text.split_once(':').map_or(text.as_str(),|(_,value)|value).trim();
    matches!(value,"в км"|"b km"|"вkm"|"bkm"|"вкм").then_some(8000)
}

fn recognize_report(
    engine: &OcrEngine,
    numeric: &OcrEngine,
    image: &image::DynamicImage,
) -> Result<Option<nexora::TripReport>> {
    let mut rows = image_rows(engine, image, 2.0)?;
    if !rows.iter().any(|row| {
        let row = row.to_lowercase();
        row.contains("заказ") && row.contains("доставлен")
    }) {
        return Ok(None);
    }
    let times=field_text(numeric,image,[0.70,0.233,0.27,0.062])?;
    if let Some(duration)=confirmed_field(&times,|text|trip_time(&text.to_lowercase())) {
        if let Some(time)=rows.iter_mut().find(|row| {
            let lower=row.to_lowercase();lower.starts_with("время")&&!lower.contains("доставки")
        }){*time=format!("Время: {duration} с");}
    }
    if let Some(mut report) = parse_report(&rows) {
        if report.fuel_ml.is_none() {
            let text = field_text(engine, image, [0.35, 0.275, 0.62, 0.055])?;
            report.fuel_ml = confirmed_field(&text,thousandths);
        }
        return Ok(Some(report));
    }
    // The Majestic report uses fixed relative positions for the four values.
    // Only use these narrow crops after confirming its title.
    let distance = field_text(engine, image, [0.35, 0.187, 0.62, 0.052])?;
    let duration = field_text(numeric, image, [0.70, 0.233, 0.27, 0.062])?;
    let fuel = field_text(engine, image, [0.35, 0.275, 0.62, 0.055])?;
    let payout = field_text(numeric, image, [0.755, 0.660, 0.22, 0.055])?;
    let (Some(distance_m), Some(duration_s), Some(payout)) = (
        confirmed_field(&distance,report_distance).or_else(||rows.iter().find(|row|row.to_lowercase().contains("пробег")).and_then(|row|report_distance(row))),
        confirmed_field(&duration,|text|trip_time(&text.to_lowercase())),
        confirmed_field(&payout,report_payout),
    ) else {
        return Ok(None);
    };
    let cargo = rows
        .iter()
        .find(|row| {
            let line = row.to_lowercase();
            line.contains("груз") && line.contains("доставлен")
        })
        .map(|row| row.chars().take(128).collect())
        .unwrap_or_default();
    Ok(Some(nexora::TripReport {
        distance_m,
        duration_s,
        fuel_ml: confirmed_field(&fuel,thousandths).or_else(||rows.iter().find(|row|row.to_lowercase().contains("топливо")).and_then(|row|thousandths(row))),
        payout,
        cargo,
    }))
}

fn region_image(region: Region) -> Result<image::DynamicImage> {
    let mut pixels = capture(region, region.width, region.height)?;
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    let image = image::RgbaImage::from_raw(region.width, region.height, pixels)
        .ok_or("Некорректное изображение HUD")?;
    Ok(image::DynamicImage::ImageRgba8(image))
}

fn capture_report(
    engine: &OcrEngine,
    numeric: &OcrEngine,
    region: Region,
    latched:Option<&nexora::TripReport>,
) -> Result<Option<nexora::TripReport>> {
    let image = region_image(region)?;
    let header = image.crop_imm(0, 0, image.width(), (image.height()/4).max(1));
    if !image_rows(engine, &header, 1.5)?.iter().any(|row| {
        let row = row.to_lowercase();
        row.contains("заказ") && row.contains("доставлен")
    }) {
        return Ok(None);
    }
    if let Some(report)=latched{return Ok(Some(report.clone()));}
    recognize_report(engine, numeric, &image)
}

fn foreground_game(names: &str) -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let mut buffer = [0u16; 2048];
        let mut length = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length);
        CloseHandle(process);
        if ok == 0 {
            return false;
        }
        let path = String::from_utf16_lossy(&buffer[..length as usize]);
        let Some(name) = path.rsplit(['\\', '/']).next() else {
            return false;
        };
        names
            .split(',')
            .any(|expected| expected.trim().eq_ignore_ascii_case(name))
    }
}

fn truck_job(job: &str) -> bool {
    job.to_lowercase().contains("дальноб")
}

fn config_key(server: &str, job: &str) -> String {
    format!("farm_capture_job/{server}/{}", job.trim().to_lowercase())
}

fn config(ledger: &nexora::Ledger, server: &str, job: &str) -> Result<Config> {
    let saved = setting(ledger, &config_key(server, job))?.or(setting(ledger, &format!("farm_capture/{server}"))?);
    let mut result: Config = saved
        .map(|value| serde_json::from_str(&value).map_err(err))
        .transpose()
        .map(|value| value.unwrap_or_default())?;
    if !truck_job(job) {
        result.delivery = false;
        result.report_region = None;
    }
    Ok(result)
}

fn ready(settings: &Config, job: &str) -> bool {
    settings.slots.iter().any(|slot|slot.track) || truck_job(job) && (settings.delivery || settings.report_region.is_some())
}

pub fn hud_configured(ledger:&nexora::Ledger,server:&str,job:&str)->Result<bool>{
    Ok(ready(&config(ledger,server,job)?,job))
}

#[tauri::command]
pub async fn farm_capture(
    app: AppHandle,
    state: tauri::State<'_, State>,
    name: String,
    data: Value,
) -> Result<Value> {
    let state = state.inner().clone();
    let preview = name == "preview";
    let hidden = if preview {
        app.webview_windows().into_values().filter(|window| {
            window.is_visible().unwrap_or(false) && window.hide().is_ok()
        }).collect::<Vec<_>>()
    } else { Vec::new() };
    let result=blocking(move||{
        if name=="preview"{
            std::thread::sleep(Duration::from_secs(3));
            let ledger=open(&state.path)?;
            let names=setting(&ledger,"game_processes")?.unwrap_or_else(||crate::game_monitor::GAME_PROCESSES.into());
            if !foreground_game(&names){return Err("Переключитесь на окно GTA перед снимком".into());}
            let region=foreground_monitor().ok_or("Экран GTA недоступен")?;
            if region.width==0||region.height==0{return Err("Экран недоступен".into());}
            let factor=(2048.0/f64::from(region.width.max(region.height))).min(1.0);
            let width=(f64::from(region.width)*factor).round() as u32;
            let height=(f64::from(region.height)*factor).round() as u32;
            let mut pixels=capture(region,width,height)?;
            for pixel in pixels.chunks_exact_mut(4){pixel.swap(0,2);pixel[3]=255;}
            let image=image::RgbaImage::from_raw(width,height,pixels).ok_or("Некорректное изображение")?;
            let mut bytes=Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(image).write_to(&mut bytes,image::ImageFormat::WebP).map_err(err)?;
            return Ok(json!({"region":region,"image":format!("data:image/webp;base64,{}",STANDARD.encode(bytes.into_inner()))}));
        }
        let ledger=open(&state.path)?;
        let server=ledger.active_server().map_err(err)?.ok_or("Выберите сервер")?;
        let job=data["job"].as_str().unwrap_or("").trim();
        let active_session=setting(&ledger,"farm_capture_session")?.unwrap_or_default();
        let active_job=ledger.farm_sessions(&server,super::now()).map_err(err)?.into_iter()
            .find(|session|session.id==active_session&&session.state==nexora::FarmState::Running).map(|session|session.title);
        match name.as_str(){
            "status"=>{let settings=config(&ledger,&server,job)?;Ok(json!({"config":settings,"session":if active_job.is_some(){active_session}else{String::new()},"activeJob":active_job,
                "ready":ready(&settings,job),"status":STATUS.lock().map_err(err)?.clone()}))},
            "save"=>{
                if job.is_empty()||job.chars().count()>128{return Err("Проверьте название работы".into());}
                let mut value:Config=serde_json::from_value(data.clone()).map_err(err)?;
                if !truck_job(job){value.delivery=false;value.report_region=None;}
                let accounts=ledger.accounts(&server).map_err(err)?;
                if value.slots.len()>2||!(3..=30).contains(&value.interval)||!(1..=100_000_000).contains(&value.max_delta)
                    ||value.slots.iter().any(|slot|!accounts.iter().any(|account|account.id==slot.account)
                        ||!contains(virtual_screen(),slot.region)||slot.region.width>1024||slot.region.height>512)
                    ||(value.slots.len()==2&&value.slots[0].account==value.slots[1].account)
                    ||value.report_region.is_some_and(|region|!contains(virtual_screen(),region)||region.width>1920||region.height>1600){
                    return Err("Проверьте области, счета и ограничения автоучёта".into());
                }
                ledger.set_local_setting(&config_key(&server,job),&serde_json::to_string(&value).map_err(err)?).map_err(err)?;
                if active_job.as_deref().is_some_and(|current|current.eq_ignore_ascii_case(job)){
                    ledger.set_local_setting("farm_capture_session","").map_err(err)?;
                }
                Ok(Value::Null)
            }
            "activate"=>{
                let session=data["session"].as_str().unwrap_or("");
                if !session.is_empty(){
                    let current=ledger.farm_sessions(&server,super::now()).map_err(err)?.into_iter()
                        .find(|item|item.id==session&&item.state==nexora::FarmState::Running).ok_or("Запустите сессию фарма")?;
                    if !hud_configured(&ledger,&server,&current.title)?{return Err("Сначала выберите область HUD или отчёта".into());}
                }
                ledger.set_local_setting("farm_capture_session",session).map_err(err)?;
                ledger.set_local_setting("farm_capture_generation",&uuid::Uuid::new_v4().to_string()).map_err(err)?;
                Ok(Value::Null)
            }
            _=>Err("Неизвестное действие автоучёта".into()),
        }
    }).await;
    let mut main=None;
    for window in hidden {
        if window.label()=="main" {main=Some(window);} else {let _=window.show();}
    }
    if let Some(window)=main {let _=window.show();let _=window.set_focus();}
    result
}

#[derive(Default)]
struct Reader {
    candidate: Option<i64>,
    repeats: u8,
    initialized: bool,
    blocked: bool,
}

pub fn start(app: AppHandle, state: State) {
    std::thread::spawn(move || {
        let _ = unsafe {
            windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
            )
        };
        let mut previous = None::<(String, String, String, Config,bool)>;
        let mut readers: Vec<Reader> = Vec::new();
        let mut engine = None;
        let mut numeric_engine = None;
        let mut refresh = Instant::now();
        let mut sample = Instant::now();
        let mut report_sample = Instant::now();
        let mut report_candidate = None::<nexora::TripReport>;
        let mut report_repeats = 0u8;
        let mut report_latched = None::<nexora::TripReport>;
        let mut absent = 0u8;
        let mut latest = Vec::new();
        let mut report_status = None::<Value>;
        let mut key_down = false;
        let mut names = crate::game_monitor::GAME_PROCESSES.to_owned();
        loop {
            std::thread::sleep(Duration::from_millis(150));
            if !state.game.load(Ordering::Relaxed) {
                previous = None;
                readers.clear();
                engine = None;
                numeric_engine = None;
                report_candidate = None;
                report_latched = None;
                continue;
            }
            if refresh.elapsed() >= Duration::from_secs(2) || previous.is_none() {
                refresh = Instant::now();
                let active = (|| -> Result<_> {
                    let ledger = open(&state.path)?;
                    let server = ledger
                        .active_server()
                        .map_err(err)?
                        .ok_or("Сервер недоступен")?;
                    let session = setting(&ledger, "farm_capture_session")?
                        .filter(|value| !value.is_empty())
                        .ok_or("Автоучёт выключен")?;
                    let current = ledger
                        .farm_sessions(&server, super::now())
                        .map_err(err)?
                        .into_iter()
                        .find(|item| {
                            item.id == session
                                && item.state == nexora::FarmState::Running
                                && !super::farm_needs_confirmation(&ledger, item, state.started)
                        })
                        .ok_or("Нет активного фарма")?;
                    names = setting(&ledger, "game_processes")?
                        .unwrap_or_else(|| crate::game_monitor::GAME_PROCESSES.into());
                    let generation =
                        setting(&ledger, "farm_capture_generation")?.unwrap_or_default();
                    let settings = config(&ledger, &server, &current.title)?;
                    if !ready(&settings,&current.title) {
                        return Err("Области HUD не настроены".into());
                    }
                    let truck=truck_job(&current.title);
                    Ok((server, current.id, generation, settings,truck))
                })();
                let active = active.ok();
                if active != previous {
                    readers = active
                        .as_ref()
                        .map(|(_, _, _, config,_)| {
                            config.slots.iter().map(|_| Reader::default()).collect()
                        })
                        .unwrap_or_default();
                    previous = active;
                    sample = Instant::now();
                    report_candidate = None;
                    report_latched = None;
                    report_repeats = 0;
                    absent = 0;
                    latest.clear();
                    report_status = None;
                    if let Ok(mut status) = STATUS.lock() {
                        *status = None;
                    }
                }
                if previous.is_none() {
                    refresh = Instant::now();
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                }
            }
            let Some((server, session, _, settings,truck)) = previous.as_ref() else {
                continue;
            };
            if !foreground_game(&names) {
                for reader in &mut readers {
                    reader.candidate=None;
                    reader.repeats=0;
                }
                key_down = false;
                continue;
            }
            if *truck && (settings.delivery || settings.report_region.is_some()) {
                let down = unsafe { GetAsyncKeyState(0x45) } < 0;
                if down && !key_down {
                    sample = Instant::now() - Duration::from_secs(settings.interval);
                    report_sample = Instant::now() - Duration::from_secs(2);
                }
                key_down = down;
            }
            let balance_interval=if readers.iter().any(|reader|reader.repeats==1&&!reader.blocked){Duration::from_millis(600)}else{Duration::from_secs(settings.interval)};
            let balance_due = !settings.slots.is_empty() && sample.elapsed() >= balance_interval;
            let report_region = if *truck {settings.report_region.or_else(||settings.delivery.then(foreground_monitor).flatten().map(centered_report))}else{None};
            let report_due = report_region.is_some()
                && report_sample.elapsed() >= if report_candidate.is_some()&&report_repeats==1 {Duration::from_millis(450)}else{Duration::from_secs(1)};
            if !balance_due && !report_due {
                continue;
            }
            let engine = match engine.get_or_insert_with(create_engine) {
                Ok(engine) => engine,
                Err(error) => {
                    if let Ok(mut status) = STATUS.lock() {
                        *status = Some(json!({"error":error.to_string()}));
                    }
                    continue;
                }
            };
            let numeric = numeric_engine.get_or_insert_with(|| {
                Language::CreateLanguage(&"en-US".into())
                    .and_then(|language| OcrEngine::TryCreateFromLanguage(&language))
                    .unwrap_or_else(|_| engine.clone())
            });
            let mut changed = false;
            let mut captured = false;
            if balance_due {
                sample = Instant::now();
                latest.clear();
                for (slot, reader) in settings.slots.iter().zip(&mut readers) {
                    if reader.blocked {
                        latest.push(json!({"account":slot.account,"review":true}));
                        continue;
                    }
                    captured=true;
                    match read_balance(numeric, slot.region) {
                        Ok(Some(value)) => {
                            if reader.candidate == Some(value) {
                                reader.repeats = reader.repeats.saturating_add(1);
                            } else {
                                reader.candidate = Some(value);
                                reader.repeats = 1;
                            }
                            if reader.repeats >= 2 {
                                if slot.track {
                                    let outcome = open(&state.path).and_then(|mut ledger| {
                                        ledger
                                            .observe_farm_balance(
                                                server,
                                                session,
                                                &slot.account,
                                                value,
                                                super::now(),
                                                !reader.initialized,
                                                settings.max_delta,
                                            )
                                            .map_err(err)
                                    });
                                    match outcome {
                                        Ok(nexora::ObservedBalance::NeedsReview) => {
                                            reader.blocked = true
                                        }
                                        Ok(nexora::ObservedBalance::Recorded) => changed = true,
                                        Ok(_) => (),
                                        Err(_) => reader.blocked = true,
                                    }
                                }
                                reader.initialized = true;
                            }
                            latest.push(json!({"account":slot.account,"value":value.to_string(),"stable":reader.repeats>=2,"review":reader.blocked}));
                        }
                        Ok(None) => {
                            reader.candidate = None;
                            reader.repeats = 0;
                            latest.push(json!({"account":slot.account,"unreadable":true}));
                        }
                        Err(error) => {
                            latest.push(json!({"account":slot.account,"error":error}));
                        }
                    }
                }
            }
            if report_due {
                report_sample = Instant::now();
                if let Some(region) = report_region {
                    captured=true;
                    match capture_report(engine, numeric, region,report_latched.as_ref()) {
                        Ok(Some(report)) => {
                            absent = 0;
                            if report_candidate.as_ref() == Some(&report) {
                                report_repeats = report_repeats.saturating_add(1);
                            } else {
                                report_candidate = Some(report.clone());
                                report_repeats = 1;
                            }
                            if report_repeats >= 2
                                && report_latched.is_none()
                            {
                                match open(&state.path).and_then(|mut ledger| {
                                    ledger
                                        .record_farm_trip(server, session, super::now(), &report)
                                        .map_err(err)
                                }) {
                                    Ok(recorded) => {
                                        report_latched = Some(report.clone());
                                        report_status =
                                            Some(json!({"recorded":true,"report":report}));
                                        changed |= recorded;
                                    }
                                    Err(error) => report_status = Some(json!({"error":error})),
                                }
                            }
                        }
                        Ok(None) => {
                            report_candidate = None;
                            report_repeats = 0;
                            absent = absent.saturating_add(1);
                            if absent >= 2 {
                                report_latched = None;
                            }
                        }
                        Err(error) => report_status = Some(json!({"error":error})),
                    }
                }
            }
            if let Ok(mut status) = STATUS.lock() {
                *status = Some(json!({"rows":latest,"trip":report_status}));
            }
            if captured {if let Some(window)=app.get_webview_window("widget-farm") {
                let _=window.emit("nexora-farm-capture",());
            }}
            if changed {
                let _ = app.emit("nexora-refresh", ());
            }
        }
    });
}

#[cfg(test)]
#[test]
fn report_settings_and_balance_regions_are_scoped_to_the_selected_job() {
    let ledger=nexora::Ledger::open(":memory:").unwrap();
    let legacy=Config{delivery:true,report_region:Some(Region{x:10,y:20,width:150,height:150}),..Config::default()};
    ledger.set_local_setting("farm_capture/Phoenix",&serde_json::to_string(&legacy).unwrap()).unwrap();
    let truck=config(&ledger,"Phoenix","Дальнобойщик").unwrap();
    assert!(ready(&truck,"Дальнобойщик"));
    let taxi=config(&ledger,"Phoenix","Таксист").unwrap();
    assert!(!taxi.delivery&&taxi.report_region.is_none()&&!ready(&taxi,"Таксист"));
    let personal=Config{slots:vec![Slot{account:"cash".into(),region:Region{x:1,y:2,width:40,height:20},track:true}],interval:7,..Config::default()};
    ledger.set_local_setting(&config_key("Phoenix","Таксист"),&serde_json::to_string(&personal).unwrap()).unwrap();
    assert!(hud_configured(&ledger,"Phoenix","Таксист").unwrap());
    assert_eq!(config(&ledger,"Phoenix","Таксист").unwrap().interval,7);
    assert_eq!(config(&ledger,"Phoenix","Дальнобойщик").unwrap().interval,3);
}

#[cfg(test)]
#[test]
fn parses_only_single_exact_nonnegative_balance() {
    assert_eq!(parse_balance("$20 850 000"), Some(20_850_000));
    assert_eq!(parse_balance("12,345,678"), Some(12_345_678));
    assert_eq!(
        parse_balance("9007199254740993"),
        Some(9_007_199_254_740_993)
    );
    for invalid in [
        "12 34",
        "$-123",
        "12 345\n67 890",
        "20 O50 000",
        "9223372036854775808",
    ] {
        assert_eq!(parse_balance(invalid), None);
    }
}

#[cfg(test)]
#[test]
fn parses_majestic_delivery_report() {
    let rows = [
        "ЗАКАЗ ДОСТАВЛЕН",
        "Груз \"Овощи и фрукты\" доставлен в Шоссе 68",
        "Пробег: 8 км",
        "Время: 5 м 39 с",
        "Топливо: 6 л",
        "Оплата за груз: +$6 472",
        "Всего: + 22 + 3 + $6 472",
    ]
    .map(str::to_owned);
    let trip = parse_report(&rows).unwrap();
    assert_eq!(
        (trip.distance_m, trip.duration_s, trip.fuel_ml, trip.payout),
        (8000, 339, Some(6000), 6472),
        "{rows:?}"
    );
    assert!(parse_report(&rows[1..]).is_none());
}

#[cfg(test)]
#[test]
#[ignore = "uses screenshots explicitly supplied for OCR acceptance"]
fn recognizes_supplied_majestic_screenshots() {
    let _ = unsafe {
        windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
        )
    };
    let engine = create_engine().unwrap();
    let numeric = Language::CreateLanguage(&"en-US".into())
        .and_then(|language| OcrEngine::TryCreateFromLanguage(&language))
        .unwrap_or_else(|_| engine.clone());
    let read = |image: image::DynamicImage| image_rows(&numeric, &image, 3.0).unwrap();
    let hud = image::open(std::env::var("NEXORA_HUD_QA").unwrap()).unwrap();
    for (y, expected) in [(10, 128633), (40, 868486)] {
        let rows = read(hud.crop_imm(37, y, 91, 27));
        assert_eq!(
            rows.first().and_then(|line| parse_balance(line)),
            Some(expected),
            "{rows:?}"
        );
    }
    let report = image::open(std::env::var("NEXORA_REPORT_QA").unwrap()).unwrap();
    let trip = recognize_report(&engine, &numeric, &report.crop_imm(16, 22, 480, 583))
        .unwrap()
        .expect("Cannot parse first report");
    println!(
        "Fuel crop: {:?}",
        field_text(
            &numeric,
            &report.crop_imm(16, 22, 480, 583),
            [0.72, 0.275, 0.25, 0.055]
        )
        .unwrap()
    );
    assert_eq!(
        (trip.distance_m, trip.duration_s, trip.payout),
        (8000, 339, 6472)
    );
    let full = image::open(std::env::var("NEXORA_FULL_HUD_QA").unwrap()).unwrap();
    let crop = |x: u32, y: u32, w: u32, h: u32| {
        full.crop_imm(
            x * full.width() / 1280,
            y * full.height() / 720,
            w * full.width() / 1280,
            h * full.height() / 720,
        )
    };
    let report = crop(480, 164, 320, 390);
    for bounds in [
        [0.72, 0.187, 0.25, 0.052],
        [0.70, 0.233, 0.27, 0.052],
        [0.72, 0.275, 0.25, 0.055],
        [0.755, 0.660, 0.22, 0.055],
    ] {
        println!(
            "Field: {:?} => {:?}",
            bounds,
            field_text(&numeric, &report, bounds).unwrap()
        );
    }
    let trip = recognize_report(&engine, &numeric, &report)
        .unwrap()
        .expect("Cannot parse full screenshot report");
    assert_eq!(
        (trip.distance_m, trip.duration_s, trip.fuel_ml, trip.payout),
        (8000, 476, Some(18000), 16914)
    );
    assert_eq!(
        read(crop(259, 672, 80, 20))
            .first()
            .and_then(|line| parse_balance(line)),
        Some(146352)
    );
    assert_eq!(
        read(crop(259, 693, 80, 20))
            .first()
            .and_then(|line| parse_balance(line)),
        Some(2952753)
    );
    if let Ok(path)=std::env::var("NEXORA_CONTROLLER_REPORT_QA") {
        let full=image::open(path).unwrap();
        let region=centered_report(Region{x:0,y:0,width:full.width(),height:full.height()});
        let panel=full.crop_imm(region.x as u32,region.y as u32,region.width,region.height);
        println!("Controller report rows: {:?}",image_rows(&engine,&panel,2.0).unwrap());
        println!("Controller time: {:?}",field_text(&numeric,&panel,[0.70,0.233,0.27,0.062]).unwrap());
        let trip=recognize_report(&engine,&numeric,&panel).unwrap().expect("Centered controller delivery report");
        assert_eq!((trip.distance_m,trip.duration_s,trip.payout),(11000,405,8506));
    }
}
