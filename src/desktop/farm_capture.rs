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
    Foundation::{CloseHandle, POINT, RECT},
    Graphics::Gdi::{
        BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, StretchBlt, ClientToScreen, BITMAPINFO, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
    },
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::WindowsAndMessaging::{
        GetClientRect, GetForegroundWindow, GetSystemMetrics, GetWindowThreadProcessId,
        IsIconic, IsWindowVisible, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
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
#[derive(Clone,Debug)]
struct PayoutCandidate {
    server:String,session:String,id:uuid::Uuid,amount:i64,observed_at:i64,recorded:bool,
}
impl PayoutCandidate {
    fn view(&self)->Value {json!({"session":self.session,"id":self.id.to_string(),"amount":self.amount.to_string(),
        "observedAt":self.observed_at,"format":"hunter","recorded":self.recorded})}
}
static PAYOUT:Mutex<std::collections::VecDeque<PayoutCandidate>>=Mutex::new(std::collections::VecDeque::new());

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

/// Both wallet rows must originate from one physical screenshot. Independent
/// BitBlt calls can straddle a bank/cash transfer and are never safe to post.
fn paired_region(game:Region,slots:&[Slot])->Option<Region>{
    if slots.len()!=2||slots.iter().any(|slot|!slot.track||!contains(game,slot.region))
        ||slots[0].account==slots[1].account {return None;}
    let a=slots[0].region;let b=slots[1].region;
    let right=|r:Region| i64::from(r.x)+i64::from(r.width);
    let bottom=|r:Region| i64::from(r.y)+i64::from(r.height);
    if i64::from(a.x)<right(b)&&i64::from(b.x)<right(a)&&i64::from(a.y)<bottom(b)&&i64::from(b.y)<bottom(a){
        return None; // overlapping calibrations can read the same wallet
    }
    let x=a.x.min(b.x);let y=a.y.min(b.y);
    let width=u32::try_from(right(a).max(right(b))-i64::from(x)).ok()?;
    let height=u32::try_from(bottom(a).max(bottom(b))-i64::from(y)).ok()?;
    if width>2048||height>2048{return None;}
    Some(Region{x,y,width,height})
}

fn paired_balances(engine:&OcrEngine, game:Region, slots:&[Slot]) -> Result<Option<[i64;2]>> {
    let Some(region)=paired_region(game,slots) else{return Ok(None);};
    let Region{x,y,..}=region;
    let frame=region_image(region)?;
    let mut values=[0;2];
    for (i,slot) in slots.iter().enumerate(){
        let r=slot.region;
        let crop=frame.crop_imm((i64::from(r.x)-i64::from(x)) as u32,(i64::from(r.y)-i64::from(y)) as u32,r.width,r.height);
        let rows=image_rows(engine,&crop,3.0)?;
        let Some(value)=rows.first().filter(|_|rows.len()==1).and_then(|row|parse_balance(row)) else {return Ok(None);};
        values[i]=value;
    }
    Ok(Some(values))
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

fn hunter_header(rows:&[String])->bool {
    rows.iter().any(|row|row.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()=="заказ выполнен")
}

fn hunter_row_amount(line:&str,label:&str)->Option<i64> {
    let lower=line.trim().to_lowercase();
    if !lower.starts_with(label)||lower.matches('$').count()!=1{return None;}
    let rest=lower.strip_prefix(label)?;
    if !rest.trim_start().starts_with(':'){return None;}
    parse_balance(rest.rsplit_once('$')?.1).filter(|v|*v>0)
}

fn parse_hunter_report(rows:&[String])->Option<i64> {
    if !hunter_header(rows){return None;}
    let goal:Vec<_>=rows.iter().filter(|row|row.trim().to_lowercase().starts_with("цели выполнены")).collect();
    let total:Vec<_>=rows.iter().filter(|row|row.trim().to_lowercase().starts_with("всего")).collect();
    // Official order result repeats the cash reward on both rows. They
    // must agree; experience/rank numbers are not currency or a second payout.
    if goal.len()!=1||total.len()!=1{return None;}
    let goal=hunter_row_amount(goal[0],"цели выполнены")?;
    let total=hunter_row_amount(total[0],"всего")?;
    (goal==total).then_some(total)
}

enum HunterFrame {Absent,Unreadable,Payout(i64)}
fn capture_hunter_report(engine:&OcrEngine,region:Region,latched:Option<i64>)->Result<HunterFrame> {
    let image=region_image(region)?;
    let header=image.crop_imm(0,0,image.width(),(image.height()/4).max(1));
    if !hunter_header(&image_rows(engine,&header,1.5)?){return Ok(HunterFrame::Absent);}
    if let Some(value)=latched{return Ok(HunterFrame::Payout(value));}
    Ok(parse_hunter_report(&image_rows(engine,&image,2.0)?).map_or(HunterFrame::Unreadable,HunterFrame::Payout))
}

#[derive(Clone,Debug,PartialEq,Eq)]
enum ReportValue {Trip(nexora::TripReport),Hunter(i64)}

#[derive(Default)]
struct ReportLatch {
    candidate:Option<ReportValue>,
    repeats:u8,
    latched:Option<ReportValue>,
    absent:u8,
}
impl ReportLatch {
    fn pending(&self)->bool{self.candidate.is_some()&&self.repeats==1}
    fn interrupt(&mut self){self.candidate=None;self.repeats=0;self.absent=0;}
    fn observe(&mut self,value:Option<ReportValue>)->Option<ReportValue>{
        match value {
            Some(value)=>{
                self.absent=0;
                if self.candidate.as_ref()==Some(&value){self.repeats=self.repeats.saturating_add(1);}
                else{self.candidate=Some(value.clone());self.repeats=1;}
                (self.repeats>=2&&self.latched.is_none()).then_some(value)
            }
            None=>{
                self.candidate=None;self.repeats=0;self.absent=self.absent.saturating_add(1);
                if self.absent>=2{self.latched=None;}
                None
            }
        }
    }
    fn mark_seen(&mut self,value:ReportValue){self.latched=Some(value);}
}

// Identify only the foreground window using ordinary OS metadata (no process memory).
// Configuration names still have to match the known GTA executable basenames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GameWindow {
    handle: isize,
    client: Region,
}

fn foreground_game(names: &str) -> Option<GameWindow> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() || IsIconic(hwnd) != 0 || IsWindowVisible(hwnd) == 0 {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut buffer = [0u16; 2048];
        let mut length = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buffer[..length as usize]);
        let name = path.rsplit(['\\', '/']).next()?;
        let known = crate::game_monitor::GAME_PROCESSES.split(',').any(|item| item.trim().eq_ignore_ascii_case(name));
        if !known || !names.split(',').any(|item| item.trim().eq_ignore_ascii_case(name)) {
            return None;
        }
        let mut rect: RECT = std::mem::zeroed();
        let mut origin: POINT = std::mem::zeroed();
        if GetClientRect(hwnd, &mut rect) == 0 || ClientToScreen(hwnd, &mut origin) == 0
            || rect.right <= 0 || rect.bottom <= 0 || GetForegroundWindow()!=hwnd {
            return None;
        }
        let client=Region{x:origin.x,y:origin.y,width:rect.right as u32,height:rect.bottom as u32};
        if !contains(virtual_screen(),client) {return None;}
        Some(GameWindow{handle:hwnd as isize,client})
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
struct Capability {
    mode: String,
    balance: bool,
    report: Option<String>,
    reason: String,
    #[serde(default)]
    resources: bool,
}
impl Capability {
    fn manual() -> Self {
        Self{mode:"manual".into(),balance:false,report:None,reason:"unverified_report".into(),resources:false}
    }
    fn allowed(&self) -> bool {self.balance || self.report.is_some()}
    fn truck(&self) -> bool {self.report.as_deref()==Some("truck")}
    fn hunter(&self) -> bool {self.report.as_deref()==Some("hunter")}
}

// Curated official-job evidence shared with the UI. Unknown and custom titles fail closed.
fn capability(job:&str)->Capability {
    static CAPS:std::sync::OnceLock<std::collections::HashMap<String,Capability>>=std::sync::OnceLock::new();
    let table=CAPS.get_or_init(|| {
        let source:std::collections::HashMap<String,Capability>=serde_json::from_str(include_str!("../../assets/majestic-farm-capabilities.json")).unwrap_or_default();
        source.into_iter().map(|(name,cap)|(name.trim().to_lowercase(),cap)).collect()
    });
    table.get(&job.trim().to_lowercase()).cloned().unwrap_or_else(Capability::manual)
}

fn sanitize_config(settings:&mut Config,cap:&Capability) {
    if !cap.balance {settings.slots.clear();}
    if !cap.truck() {settings.delivery=false;}
    if cap.report.is_none() {settings.report_region=None;}
    if cap.hunter() && settings.report_region.is_some() && !settings.slots.is_empty() {
        // Fail closed on any incompatible persisted config.
        *settings=Config::default();
    }
}

fn config_key(server: &str, job: &str) -> String {
    format!("farm_capture_job/{server}/{}", job.trim().to_lowercase())
}

fn config(ledger: &nexora::Ledger, server: &str, job: &str) -> Result<Config> {
    let cap=capability(job);
    if !cap.allowed() {return Ok(Config::default());}
    let mut saved = setting(ledger, &config_key(server, job))?;
    // Only the previously supported truck format may inherit the legacy calibration.
    // Every other job requires its own explicit setup.
    if saved.is_none() && cap.truck() {saved=setting(ledger,&format!("farm_capture/{server}"))?;}
    let mut result: Config = saved
        .map(|value| serde_json::from_str(&value).map_err(err))
        .transpose()
        .map(|value| value.unwrap_or_default())?;
    sanitize_config(&mut result,&cap);
    Ok(result)
}

fn ready(settings: &Config, job: &str) -> bool {
    let cap=capability(job);
    cap.balance && settings.slots.iter().any(|slot|slot.track)
        || cap.truck() && (settings.delivery || settings.report_region.is_some())
        || cap.hunter() && settings.report_region.is_some()
}

// Lock the selected hunter accounting method for the lifetime of this session.
// A session that already used legacy HUD checkpoints cannot switch to report income.
fn hunter_method(ledger:&nexora::Ledger,server:&str,session:&str,settings:&Config,cap:&Capability,save:bool)->Result<bool>{
    if !cap.hunter(){return Ok(true);}
    let method=if settings.report_region.is_some() && settings.slots.is_empty(){"hunter_report"}
        else if settings.report_region.is_none()&&settings.slots.iter().any(|slot|slot.track){"hud"}else{return Ok(false);};
    let key=format!("farm_capture_method/{session}");
    if let Some(previous)=setting(ledger,&key)?{return Ok(previous==method);}
    if method=="hunter_report" {
        for account in ledger.accounts(server).map_err(err)? {
            if setting(ledger,&format!("farm_ocr/{session}/{}",account.id))?.is_some(){return Ok(false);}
        }
    }
    if save{ledger.set_local_setting(&key,method).map_err(err)?;}
    Ok(true)
}

fn payout_for(server:&str,session:&str)->Option<Value>{
    let pending=PAYOUT.lock().ok()?;
    let same=|p:&&PayoutCandidate|p.server==server&&p.session==session;
    pending.iter().filter(same).find(|p|!p.recorded).or_else(||pending.iter().rev().find(same)).map(|candidate|{
        let mut result=candidate.view();
        result["pending"]=json!(pending.iter().filter(same).filter(|p|!p.recorded).count());
        result
    })
}

fn confirm_payout(ledger:&mut nexora::Ledger,server:&str,session:&str,id:&str,started:i64)->Result<Value>{
    // Candidate never accepts amount or account values supplied by the frontend.
    let mut pending=PAYOUT.lock().map_err(err)?;
    let candidate=pending.iter_mut().find(|p|p.server==server&&p.session==session&&p.id.to_string()==id)
        .ok_or("Отчёт больше не доступен")?;
    if candidate.recorded{return Ok(candidate.view());}
    let now=super::now();
    let current=ledger.farm_sessions(server,now).map_err(err)?.into_iter().find(|item|item.id==session
        && item.state==nexora::FarmState::Running && !super::farm_needs_confirmation(ledger,item,started))
        .ok_or("Сессия не активна")?;
    let cap=capability(&current.title);
    let settings=config(ledger,server,&current.title)?;
    if !cap.hunter() || settings.report_region.is_none() || !settings.slots.is_empty()
        || setting(ledger,"farm_capture_session")?.as_deref()!=Some(session)
        || !hunter_method(ledger,server,session,&settings,&cap,false)?
        || setting(ledger,&format!("farm_capture_method/{session}"))?.as_deref()!=Some("hunter_report")
        || candidate.observed_at<current.started||candidate.observed_at>now||candidate.amount<=0 {
        return Err("Для этой сессии отчёт недоступен или используется учёт HUD".into());
    }
    let snapshot=super::native::achievement_notice::before_capital(ledger);
    ledger.post_farm_entry(session,&nexora::Entry{id:candidate.id,server,kind:nexora::Kind::Income,
        amount:candidate.amount,debit:None,credit:Some(&current.account),date:candidate.observed_at,
        category:"Фарм",comment:"Подтверждённый отчёт охотника (OCR)"}).map_err(err)?;
    super::native::achievement_notice::after(ledger,snapshot);
    candidate.recorded=true;
    Ok(candidate.view())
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
    let confirmed_payout = name == "confirm-payout";
    if preview && !capability(data["job"].as_str().unwrap_or("")).allowed(){return Err("Для этой работы автоучёт не подтверждён. Используйте ручной учёт.".into());}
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
            let game=foreground_game(&names).ok_or("Переключитесь на окно GTA перед снимком")?;
            let region=game.client;
            if region.width==0||region.height==0{return Err("Экран недоступен".into());}
            let factor=(2048.0/f64::from(region.width.max(region.height))).min(1.0);
            let width=(f64::from(region.width)*factor).round() as u32;
            let height=(f64::from(region.height)*factor).round() as u32;
            let mut pixels=capture(region,width,height)?;
            if foreground_game(&names)!=Some(game){return Err("Окно GTA изменилось".into());}
            for pixel in pixels.chunks_exact_mut(4){pixel.swap(0,2);pixel[3]=255;}
            let image=image::RgbaImage::from_raw(width,height,pixels).ok_or("Некорректное изображение")?;
            let mut bytes=Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(image).write_to(&mut bytes,image::ImageFormat::WebP).map_err(err)?;
            return Ok(json!({"region":region,"image":format!("data:image/webp;base64,{}",STANDARD.encode(bytes.into_inner()))}));
        }
        let mut ledger=open(&state.path)?;
        let server=ledger.active_server().map_err(err)?.ok_or("Выберите сервер")?;
        let job=data["job"].as_str().unwrap_or("").trim();
        if name=="resources-index" {return ledger.farm_resource_index(&server).map_err(err);}
        if name=="resources" {
            return ledger.farm_resource_counts(&server,data["session"].as_str().unwrap_or("")).map_err(err);
        }
        if name=="resource-adjust"||name=="resource-clear" {
            let request=uuid::Uuid::parse_str(data["requestId"].as_str().unwrap_or("")).map_err(err)?;
            let session=data["session"].as_str().unwrap_or("");
            let item=data["name"].as_str().unwrap_or("");
            if name=="resource-clear" {return ledger.clear_farm_resource(&server,session,item,request).map_err(err);}
            let delta=data["delta"].as_i64().ok_or("Введите целое количество")?;
            return ledger.adjust_farm_resource(&server,session,item,delta,request).map_err(err);
        }
        let active_session=setting(&ledger,"farm_capture_session")?.unwrap_or_default();
        let active_job=ledger.farm_sessions(&server,super::now()).map_err(err)?.into_iter()
            .find(|session|session.id==active_session&&session.state==nexora::FarmState::Running
                && !super::farm_needs_confirmation(&ledger,session,state.started)
                && hud_configured(&ledger,&server,&session.title).unwrap_or(false)
                && config(&ledger,&server,&session.title).and_then(|settings|hunter_method(&ledger,&server,&session.id,&settings,&capability(&session.title),false)).unwrap_or(false)).map(|session|session.title);
        match name.as_str(){
            "status"=>{
                let settings=config(&ledger,&server,job)?;
                let eligible=active_job.as_deref().is_some_and(|name|name.trim().to_lowercase()==job.trim().to_lowercase());
                let mut status=if eligible {
                    STATUS.lock().map_err(err)?.clone().filter(|v|v["session"].as_str()==Some(active_session.as_str()))
                }else{None};
                if eligible {
                    if let Some(payout)=payout_for(&server,&active_session) {
                        status.get_or_insert_with(||json!({"session":active_session,"rows":[]}))["payout"]=payout;
                    }
                }
                Ok(json!({"config":settings,"session":if active_job.is_some(){active_session}else{String::new()},"activeJob":active_job,
                    "ready":ready(&settings,job),"capability":capability(job),"status":status}))
            },
            "confirm-payout"=>{
                let session=data["session"].as_str().unwrap_or("");
                let id=data["id"].as_str().unwrap_or("");
                confirm_payout(&mut ledger,&server,session,id,state.started)
            },
            "save"=>{
                if job.is_empty()||job.chars().count()>128{return Err("Проверьте название работы".into());}
                let mut value:Config=serde_json::from_value(data.clone()).map_err(err)?;
                let cap=capability(job);
                if !cap.allowed(){return Err("Для этой работы автоучёт не подтверждён. Используйте ручной учёт.".into());}
                if cap.hunter() && value.report_region.is_some() && !value.slots.is_empty() {
                    return Err("Выберите один способ: отчёт охотника или учёт HUD.".into());
                }
                sanitize_config(&mut value,&cap);
                let accounts=ledger.accounts(&server).map_err(err)?;
                if value.slots.len()>2||!(3..=30).contains(&value.interval)||!(1..=100_000_000).contains(&value.max_delta)
                    ||value.slots.iter().any(|slot|!accounts.iter().any(|account|account.id==slot.account)
                        ||!contains(virtual_screen(),slot.region)||slot.region.width>1024||slot.region.height>512)
                    ||(value.slots.len()==2&&value.slots[0].account==value.slots[1].account)
                    ||value.report_region.is_some_and(|region|!contains(virtual_screen(),region)||region.width>1920||region.height>1600){
                    return Err("Проверьте области, счета и ограничения автоучёта".into());
                }
                let key=config_key(&server,job);
                let encoded=serde_json::to_string(&value).map_err(err)?;
                if active_job.as_deref().is_some_and(|current|current.eq_ignore_ascii_case(job)){
                    let generation=uuid::Uuid::new_v4().to_string();
                    ledger.set_local_settings(&[(&key,&encoded),("farm_capture_session",""),("farm_capture_generation",&generation)]).map_err(err)?;
                } else {ledger.set_local_setting(&key,&encoded).map_err(err)?;}
                Ok(Value::Null)
            }
            "activate"=>{
                let session=data["session"].as_str().unwrap_or("");
                if !session.is_empty(){
                    let current=ledger.farm_sessions(&server,super::now()).map_err(err)?.into_iter()
                        .find(|item|item.id==session&&item.state==nexora::FarmState::Running).ok_or("Запустите сессию фарма")?;
                    if !hud_configured(&ledger,&server,&current.title)?{return Err("Сначала выберите область HUD или отчёта".into());}
                    let config=config(&ledger,&server,&current.title)?;
                    if !hunter_method(&ledger,&server,session,&config,&capability(&current.title),true)? {
                        return Err("Способ учёта нельзя изменить в текущей сессии. Начните новую сессию.".into());
                    }
                }
                let generation=uuid::Uuid::new_v4().to_string();
                ledger.set_local_settings(&[("farm_capture_session",session),("farm_capture_generation",&generation)]).map_err(err)?;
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
    if confirmed_payout && result.is_ok(){let _=app.emit("nexora-refresh",());}
    result
}

fn current_capture(state:&State,server:&str,session:&str,generation:&str,settings:&Config,cap:&Capability)->bool {
    if !state.game.load(Ordering::Relaxed)||!cap.allowed(){return false;}
    (||->Result<bool>{
        let ledger=open(&state.path)?;
        if ledger.active_server().map_err(err)?.as_deref()!=Some(server)
            || setting(&ledger,"farm_capture_session")?.as_deref()!=Some(session)
            || setting(&ledger,"farm_capture_generation")?.unwrap_or_default()!=generation{return Ok(false);}
        let item=ledger.farm_sessions(server,super::now()).map_err(err)?.into_iter().find(|item|item.id==session);
        let Some(item)=item else{return Ok(false);};
        Ok(item.state==nexora::FarmState::Running && !super::farm_needs_confirmation(&ledger,&item,state.started)
            && capability(&item.title)==*cap && config(&ledger,server,&item.title)?==*settings && ready(settings,&item.title)
            && hunter_method(&ledger,server,session,settings,cap,false)?)
    })().unwrap_or(false)
}

#[derive(Default)]
struct Reader {
    candidate: Option<i64>,
    repeats: u8,
}

pub fn start(app: AppHandle, state: State) {
    std::thread::spawn(move || {
        let _ = unsafe {
            windows::Win32::System::WinRT::RoInitialize(
                windows::Win32::System::WinRT::RO_INIT_MULTITHREADED,
            )
        };
        let mut previous = None::<(String, String, String, Config,Capability)>;
        let mut readers: Vec<Reader> = Vec::new();
        let mut pair_candidate=None::<([i64;2],Instant)>;
        let mut pair_initialized=false;
        let mut aggregate_status=None::<Value>;
        let mut engine = None;
        let mut numeric_engine = None;
        let mut refresh = Instant::now();
        let mut sample = Instant::now();
        let mut report_sample = Instant::now();
        let mut report=ReportLatch::default();
        let mut latest = Vec::new();
        let mut report_status = None::<Value>;
        let mut hunter_absent = 0u8;
        let mut hunter_armed = false;
        let mut names = crate::game_monitor::GAME_PROCESSES.to_owned();
        loop {
            std::thread::sleep(Duration::from_millis(150));
            if !state.game.load(Ordering::Relaxed) {
                previous = None;
                readers.clear();
                pair_candidate=None;pair_initialized=false;aggregate_status=None;
                engine = None;
                numeric_engine = None;
                report=ReportLatch::default();
                if let Ok(mut status)=STATUS.lock(){*status=None;}
                // Pending reward remains reviewable when the game closes; the session itself is still checked on confirmation.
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
                    let cap=capability(&current.title);
                    if !cap.allowed(){return Err("Ручной учёт".into());}
                    if !hunter_method(&ledger,&server,&current.id,&settings,&cap,true)?{return Err("Используется другой способ учёта".into());}
                    Ok((server, current.id, generation, settings,cap))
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
                    pair_candidate=None;pair_initialized=false;aggregate_status=None;
                    sample = Instant::now();
                    report=ReportLatch::default();
                    latest.clear();
                    report_status = None;
                    hunter_absent=0;hunter_armed=false;
                    if let Ok(mut pending)=PAYOUT.lock() {
                        pending.retain(|p|previous.as_ref().is_some_and(|(server,session,_,_,cap)|p.server==*server&&p.session==*session&&cap.hunter()));
                    }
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
            let Some((server, session, generation, settings,cap)) = previous.as_ref() else {continue;};
            let Some(game)=foreground_game(&names) else {
                for reader in &mut readers {reader.candidate=None;reader.repeats=0;}
                pair_candidate=None;pair_initialized=false;aggregate_status=None;
                report.interrupt();
                hunter_absent=0;
                if let Ok(mut status)=STATUS.lock(){*status=None;}
                continue;
            };
            let balance_interval=if pair_candidate.is_some()||readers.iter().any(|reader|reader.repeats==1){Duration::from_millis(600)}else{Duration::from_secs(settings.interval)};
            let balance_due = cap.balance && settings.slots.iter().any(|slot|slot.track) && sample.elapsed() >= balance_interval;
            let report_region = if cap.truck() {
                settings.report_region.or_else(||settings.delivery.then(||centered_report(game.client)))
            } else if cap.hunter() {settings.report_region} else {None};
            // Independent screen-only report discovery. The original 1s header poll
            // and 450ms confirmation cadence do not depend on observing keyboard input.
            let report_due = report_region.is_some() && report_sample.elapsed() >=
                if report.pending(){Duration::from_millis(450)}else{Duration::from_secs(1)};
            if !balance_due && !report_due {continue;}
            if !current_capture(&state,server,session,generation,settings,cap) {
                previous=None;
                if let Ok(mut status)=STATUS.lock(){*status=None;}
                continue;
            }
            let engine = match engine.get_or_insert_with(create_engine) {
                Ok(engine) => engine,
                Err(error) => {
                    if let Ok(mut status) = STATUS.lock() {
                        *status = Some(json!({"session":session,"error":error.to_string()}));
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
                let started_read=Instant::now();
                let captured_at=super::now();
                let synchronized=paired_balances(numeric,game.client,&settings.slots).ok().flatten();
                if foreground_game(&names)!=Some(game)||!current_capture(&state,server,session,generation,settings,cap){
                    pair_candidate=None;pair_initialized=false;aggregate_status=None;
                    continue;
                }
                if let Some(values)=synchronized.filter(|_|started_read.elapsed()<=Duration::from_secs(6)){
                    captured=true;
                    let stable=pair_candidate.is_some_and(|(old,at)|old==values&&at.elapsed()<=Duration::from_secs(10));
                    for (i,slot) in settings.slots.iter().enumerate(){
                        latest.push(json!({"account":slot.account,"value":values[i].to_string(),"stable":stable}));
                    }
                    let total:i128=values.iter().map(|v|i128::from(*v)).sum();
                    if stable {
                        pair_candidate=None;
                        let outcome=open(&state.path).and_then(|mut ledger|{
                            let snapshot=super::native::achievement_notice::before_capital(&ledger);
                            let result=ledger.observe_unified_farm_balance(server,session,generation,
                                [settings.slots[0].account.as_str(),settings.slots[1].account.as_str()],
                                values,captured_at,!pair_initialized,settings.max_delta).map_err(err);
                            if matches!(&result,Ok(nexora::ObservedBalance::Recorded)){super::native::achievement_notice::after(&mut ledger,snapshot);}
                            result
                        });
                        let state=match outcome {
                            Ok(nexora::ObservedBalance::Recorded)=>{changed=true;pair_initialized=true;"recorded"},
                            Ok(nexora::ObservedBalance::Baseline)=>{pair_initialized=true;"baseline"},
                            Ok(nexora::ObservedBalance::Unchanged)=>{pair_initialized=true;"unchanged"},
                            Ok(nexora::ObservedBalance::AlreadyRecorded)=>{pair_initialized=true;"already-recorded"},
                            Ok(nexora::ObservedBalance::NeedsReview)|Err(_)=>{pair_initialized=false;"review"},
                        };
                        aggregate_status=Some(json!({"state":state,"visible":total.to_string()}));
                    } else {
                        pair_candidate=Some((values,Instant::now()));
                        if !aggregate_status.as_ref().is_some_and(|status|status["state"].as_str()==Some("review")) {aggregate_status=Some(json!({"state":"pending","visible":total.to_string()}));}
                    }
                } else {
                    // Partial/unreadable/independently captured rows are display
                    // only. They cannot authorize a journal write.
                    pair_candidate=None;pair_initialized=false;
                    aggregate_status=Some(json!({"state":"partial"}));
                    for (slot,reader) in settings.slots.iter().zip(&mut readers){
                        if !contains(game.client,slot.region)||foreground_game(&names)!=Some(game)
                            ||!current_capture(&state,server,session,generation,settings,cap){continue;}
                        captured=true;
                        match read_balance(numeric,slot.region){
                            Ok(Some(value)) if foreground_game(&names)==Some(game)=>{
                                if reader.candidate==Some(value){reader.repeats=reader.repeats.saturating_add(1);}
                                else{reader.candidate=Some(value);reader.repeats=1;}
                                latest.push(json!({"account":slot.account,"value":value.to_string(),"stable":reader.repeats>=2}));
                            },
                            Ok(_)=>{reader.candidate=None;reader.repeats=0;latest.push(json!({"account":slot.account,"unreadable":true}));},
                            Err(error)=>{reader.candidate=None;reader.repeats=0;latest.push(json!({"account":slot.account,"error":error}));},
                        }
                    }
                }
            }
            if report_due {
                report_sample=Instant::now();
                if let Some(region)=report_region.filter(|region|contains(game.client,*region)) {
                    if foreground_game(&names)==Some(game) && current_capture(&state,server,session,generation,settings,cap) {
                        captured=true;
                        let observation=if cap.truck() {
                            let latched=match report.latched.as_ref(){Some(ReportValue::Trip(value))=>Some(value),_=>None};
                            capture_report(engine,numeric,region,latched).map(|v|v.map(ReportValue::Trip))
                        } else {
                            let latched=match report.latched.as_ref(){Some(ReportValue::Hunter(value))=>Some(*value),_=>None};
                            match capture_hunter_report(engine,region,latched){
                                Ok(HunterFrame::Absent)=>{
                                    hunter_absent=hunter_absent.saturating_add(1);
                                    if hunter_absent>=2{hunter_armed=true;}
                                    Ok(None)
                                },
                                Ok(HunterFrame::Unreadable)=>{hunter_absent=0;report.interrupt();continue;},
                                Ok(HunterFrame::Payout(value))=>{
                                    hunter_absent=0;
                                    if !hunter_armed{continue;}
                                    Ok(Some(ReportValue::Hunter(value)))
                                },
                                Err(error)=>Err(error),
                            }
                        };
                        if foreground_game(&names)!=Some(game)||!current_capture(&state,server,session,generation,settings,cap) {
                            report.interrupt();
                            continue;
                        }
                        match observation {
                            Ok(value)=>{
                                if let Some(value)=report.observe(value) {
                                    match &value {
                                        ReportValue::Trip(trip)=>{
                                            match open(&state.path).and_then(|mut ledger|{
                                                let snapshot=super::native::achievement_notice::before_capital(&ledger);
                                                let result=ledger.record_farm_trip(server,session,super::now(),trip).map_err(err);
                                                if matches!(&result,Ok(true)){super::native::achievement_notice::after(&mut ledger,snapshot);}
                                                result
                                            }){
                                                Ok(recorded)=>{
                                                    report.mark_seen(value.clone());
                                                    report_status=Some(json!({"recorded":true,"report":trip}));
                                                    changed|=recorded;
                                                }
                                                Err(error)=>report_status=Some(json!({"error":error})),
                                            }
                                        }
                                        ReportValue::Hunter(amount)=>{
                                            report.mark_seen(value.clone());
                                            // The UI may explicitly confirm this exact report once.
                                            // Bounded FIFO: don't overwrite unreviewed reports.
                                            if let Ok(mut pending)=PAYOUT.lock(){
                                                pending.retain(|p|p.server==*server&&p.session==*session);
                                                if pending.len()>=32 {if let Some(index)=pending.iter().position(|p|p.recorded){pending.remove(index);}}
                                                if pending.len()<32 {
                                                    pending.push_back(PayoutCandidate{server:server.clone(),session:session.clone(),id:uuid::Uuid::new_v4(),
                                                        amount:*amount,observed_at:super::now(),recorded:false});
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            Err(error)=>{
                                report.interrupt();
                                if cap.truck(){report_status=Some(json!({"error":error}));}

                            }
                        }
                    }
                } else {report.interrupt();}
            }
            if let Ok(mut status) = STATUS.lock() {
                *status = Some(json!({"session":session,"rows":latest,"aggregate":aggregate_status,"trip":report_status,"payout":payout_for(server,session)}));
            }
            if captured {if let Some(window)=app.get_webview_window("widget-farm") {
                let _=window.emit("nexora-farm-capture",json!({"session":session}));
            }}
            if changed {
                let _ = app.emit("nexora-refresh", ());
            }
        }
    });
}

#[cfg(test)]
#[test]
fn paired_capture_rejects_partial_overlap_duplicate_and_out_of_bounds_regions() {
    let game=Region{x:0,y:0,width:1920,height:1080};
    let a=Slot{account:"cash".into(),track:true,region:Region{x:1400,y:50,width:200,height:30}};
    let b=Slot{account:"bank".into(),track:true,region:Region{x:1400,y:85,width:220,height:30}};
    assert_eq!(paired_region(game,&[a.clone(),b.clone()]),Some(Region{x:1400,y:50,width:220,height:65}));
    assert!(paired_region(game,&[a.clone()]).is_none());
    let mut bad=b.clone();bad.track=false;
    assert!(paired_region(game,&[a.clone(),bad]).is_none());
    let mut bad=b.clone();bad.account=a.account.clone();
    assert!(paired_region(game,&[a.clone(),bad]).is_none());
    let mut bad=b.clone();bad.region=a.region;
    assert!(paired_region(game,&[a.clone(),bad]).is_none());
    let mut bad=b;bad.region.x=1900;
    assert!(paired_region(game,&[a,bad]).is_none());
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

#[cfg(test)]
#[test]
fn hunter_order_payout_requires_matching_cash_and_rejects_unrelated_results(){
    let rows=["ЗАКАЗ ВЫПОЛНЕН","Заяц","Цели выполнены: +$5 600","Всего: +144 +30 +$5 600"].map(str::to_owned);
    assert_eq!(parse_hunter_report(&rows),Some(5600));
    assert!(parse_report(&rows).is_none()); // Never truck statistics.
    for bad in [
        ["ВЫ ПОЙМАЛИ РЫБУ","Вес 0.25 KG","Опыт: +30","Всего: +$5 600"],
        ["СКУПЩИК РЕСТОРАНА","Продать","Цели выполнены: +$5 600","Итого к продаже: $5 600"],
        ["ЗАКАЗ ВЫПОЛНЕН","Заяц","Цели выполнены: +$5 600","Всего: +144 +30 +$6 500"],
        ["ЗАКАЗ ВЫПОЛНЕН","Заяц","Цели выполнены: +$5 600","Всего: +$1 +$5 600"],
        ["ЗАКАЗ ВЫПОЛНЕН","Заяц","Цели выполнены: +5 600","Всего: +144 +30 +5 600"],
        ["ЗАКАЗ ВЫПОЛНЕН","Заяц","Цели выполнены: +$5 600","Всего: +144 +30 +$0"],
    ] {assert_eq!(parse_hunter_report(&bad.map(str::to_owned)),None);}
    let mut duplicate=rows.to_vec();
    duplicate.push("Всего: ?".into());
    assert_eq!(parse_hunter_report(&duplicate),None);
}

#[cfg(test)]
#[test]
fn report_latch_rejects_single_frame_and_duplicates_without_keyboard(){
    let truck=ReportValue::Trip(nexora::TripReport{distance_m:8000,duration_s:339,fuel_ml:Some(6000),payout:6472,cargo:"QA".into()});
    let hunter=ReportValue::Hunter(5600);
    for value in [truck,hunter]{
        let mut latch=ReportLatch::default();
        assert!(latch.observe(Some(value.clone())).is_none());
        assert!(latch.pending());
        latch.interrupt(); // loss of foreground cannot complete the two-frame pair
        assert!(latch.observe(Some(value.clone())).is_none());
        assert_eq!(latch.observe(Some(value.clone())),Some(value.clone()));
        latch.mark_seen(value.clone());
        for _ in 0..3{assert!(latch.observe(Some(value.clone())).is_none());}
        latch.observe(None); // a single absent frame is not a new report
        assert!(latch.observe(Some(value.clone())).is_none());
        latch.observe(None);latch.observe(None);
        assert!(latch.observe(Some(value.clone())).is_none());
        assert_eq!(latch.observe(Some(value.clone())),Some(value));
    }
}

#[cfg(test)]
#[test]
fn manual_jobs_reject_stale_calibration_and_unsupported_titles(){
    let ledger=nexora::Ledger::open(":memory:").unwrap();
    let stale=Config{slots:vec![Slot{account:"cash".into(),region:Region{x:0,y:0,width:40,height:20},track:true}],
        report_region:Some(Region{x:0,y:0,width:300,height:300}),delivery:true,..Config::default()};
    ledger.set_local_setting("farm_capture/Phoenix",&serde_json::to_string(&stale).unwrap()).unwrap();
    for title in ["Рыбак","Повар","Непроверенная работа","Рыбак + дальнобой",""]{
        assert!(!capability(title).allowed(),"{title}");
        ledger.set_local_setting(&config_key("Phoenix",title),&serde_json::to_string(&stale).unwrap()).unwrap();
        assert!(!ready(&stale,title));
        assert!(config(&ledger,"Phoenix",title).unwrap().slots.is_empty());
        assert!(!hud_configured(&ledger,"Phoenix",title).unwrap());
    }
    assert!(capability(" ДАЛЬНОБОЙ ").truck());
    assert!(capability("Охотник").hunter());
    assert!(!ready(&config(&ledger,"Phoenix","Охотник").unwrap(),"Охотник"));
    let mut mixed=stale.clone();sanitize_config(&mut mixed,&capability("Охотник"));
    assert!(!ready(&mixed,"Охотник"));
}

#[cfg(test)]
#[test]
fn hunter_confirm_once_and_method_cannot_mix(){
    let mut ledger=nexora::Ledger::open(":memory:").unwrap();
    let cash=ledger.create_account("Phoenix","Cash",true).unwrap();
    let now=super::now();
    let session=ledger.start_farm_with_capture("Phoenix",&cash,"Охотник",now,true).unwrap();
    let report=Config{report_region:Some(Region{x:10,y:20,width:300,height:300}),..Config::default()};
    let hud=Config{slots:vec![Slot{account:cash.clone(),region:Region{x:0,y:0,width:40,height:20},track:true}],..Config::default()};
    let cap=capability("Охотник");
    ledger.set_local_setting(&config_key("Phoenix","Охотник"),&serde_json::to_string(&report).unwrap()).unwrap();
    assert!(hunter_method(&ledger,"Phoenix",&session,&report,&cap,true).unwrap());
    assert!(!hunter_method(&ledger,"Phoenix",&session,&hud,&cap,true).unwrap());
    let id=uuid::Uuid::new_v4();
    PAYOUT.lock().unwrap().push_back(PayoutCandidate{server:"Phoenix".into(),session:session.clone(),id,
        amount:5600,observed_at:now,recorded:false});
    assert!(confirm_payout(&mut ledger,"Phoenix",&session,"invalid",now).is_err());
    assert_eq!(ledger.balance("Phoenix",&cash).unwrap(),0);
    assert_eq!(confirm_payout(&mut ledger,"Phoenix",&session,&id.to_string(),now).unwrap()["recorded"],true);
    assert_eq!(confirm_payout(&mut ledger,"Phoenix",&session,&id.to_string(),now).unwrap()["recorded"],true);
    assert_eq!(ledger.balance("Phoenix",&cash).unwrap(),5600);
    let row=ledger.farm_sessions("Phoenix",now).unwrap().into_iter().find(|row|row.id==session).unwrap();
    assert_eq!(row.income,5600);assert!(row.trips.is_empty());
    PAYOUT.lock().unwrap().retain(|p|p.session!=session);
}

#[cfg(test)]
#[test]
#[ignore = "native Windows Russian OCR, official hunter result supplied locally"]
fn recognizes_official_hunter_result(){
    let _=unsafe{windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED)};
    let engine=create_engine().unwrap();
    let image=image::open(std::env::var("NEXORA_HUNTER_REPORT_QA").unwrap()).unwrap();
    let rows=image_rows(&engine,&image,2.0).unwrap();
    assert_eq!(parse_hunter_report(&rows),Some(5600),"{rows:?}");
}

/// Narrow screen OCR for the optional local connection monitor. This reuses the
/// existing foreground-only, known-GTA-client capture boundary; no images are
/// written, returned to the WebView, or transmitted.
pub(super) fn afk_observation(
    engine:&OcrEngine, english:Option<&OcrEngine>, target:&crate::afk_monitor::Target,
    still_active:impl Fn()->bool,
)->Result<crate::afk_monitor::Observation>{
    use crate::afk_monitor::{self,Observation};
    let names=crate::game_monitor::GAME_PROCESSES;
    let Some(game)=foreground_game(names) else{return Ok(Observation::Waiting);};
    let mut images=Vec::new();
    for edges in [afk_monitor::HEADER,afk_monitor::CENTER,afk_monitor::DIALOG]{
        if !still_active()||foreground_game(names)!=Some(game){return Ok(Observation::Waiting);}
        let Some((x,y,w,h))=afk_monitor::relative_crop(game.client.width,game.client.height,edges) else{return Ok(Observation::Uncertain);};
        let region=Region{x:game.client.x.saturating_add(x as i32),y:game.client.y.saturating_add(y as i32),width:w,height:h};
        let scale=(2048.0/f64::from(w.max(h))).min(3.0);
        let width=(f64::from(w)*scale).round().max(1.0) as u32;
        let height=(f64::from(h)*scale).round().max(1.0) as u32;
        let pixels=capture(region,width,height)?;
        images.push((pixels,width,height));
    }
    if !still_active()||foreground_game(names)!=Some(game){return Ok(Observation::Waiting);}
    let mut rows=Vec::new();
    for (pixels,w,h) in &images{
        if !still_active(){return Ok(Observation::Waiting);}
        rows.push(recognize_rows(engine,pixels,*w,*h)?);
    }
    // A second local language may recover the known English reason from the
    // same captured dialog. Merge only exact lines; an unknown reason remains unknown.
    if let Some(english)=english {
        if still_active() {
            let (pixels,w,h)=&images[2];
            if let Ok(extra)=recognize_rows(english,pixels,*w,*h){
                for line in extra{if !rows[2].contains(&line){rows[2].push(line);}}
            }
        }
    }
    if !still_active()||foreground_game(names)!=Some(game){return Ok(Observation::Waiting);}
    Ok(afk_monitor::classify(target,&rows[0],&rows[1],&rows[2]))
}
pub(super) fn afk_engines()->windows::core::Result<(OcrEngine,Option<OcrEngine>)>{
    let primary=create_engine()?;
    let english=Language::CreateLanguage(&"en-US".into()).and_then(|language|OcrEngine::TryCreateFromLanguage(&language)).ok();
    Ok((primary,english))
}
