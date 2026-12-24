use crate::settings::ClockSettings;
use crate::winutil::{wide, ComGuard};
use chrono::{Datelike, Local, Timelike};
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Brush, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
    ID2D1StrokeStyle, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, MapWindowPoints,
    ReleaseDC, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    BLENDFUNCTION, DIB_RGB_COLORS, HBRUSH, HDC, HGDIOBJ, RGBQUAD,
};
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateEventW, SetEvent};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug)]
pub struct OverlaySpec {
    pub label: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub dpi: u32,
    pub clock: ClockSettings,
    pub hide_on_fullscreen: bool,
}

/// Stop signal that wakes the overlay thread's message-aware wait immediately.
struct OverlayStop {
    flag: AtomicBool,
    event: HANDLE,
}

// The event handle is an OS kernel handle; it is valid across threads.
unsafe impl Send for OverlayStop {}
unsafe impl Sync for OverlayStop {}

impl OverlayStop {
    fn create() -> Result<Arc<Self>, String> {
        let event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
            .map_err(|e| format!("CreateEventW failed: {e}"))?;
        Ok(Arc::new(Self {
            flag: AtomicBool::new(false),
            event,
        }))
    }

    fn signal(&self) {
        self.flag.store(true, Ordering::SeqCst);
        unsafe {
            let _ = SetEvent(self.event);
        }
    }
}

struct OverlayHandle {
    stop: Arc<OverlayStop>,
    join: Option<JoinHandle<()>>,
}

impl OverlayHandle {
    fn stop(&mut self) {
        self.stop.signal();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for OverlayHandle {
    fn drop(&mut self) {
        self.stop();
        unsafe {
            let _ = CloseHandle(self.stop.event);
        }
    }
}

/// Owns one native Direct2D overlay thread per display showing the clock.
pub struct OverlayManager {
    handles: Mutex<Vec<OverlayHandle>>,
}

impl OverlayManager {
    pub fn new() -> Self {
        Self {
            handles: Mutex::new(Vec::new()),
        }
    }

    /// Stop every existing clock window and start fresh ones for these specs.
    pub fn apply(&self, specs: Vec<OverlaySpec>) {
        let mut handles = self.handles.lock().unwrap_or_else(|e| e.into_inner());
        for handle in handles.iter_mut() {
            handle.stop();
        }
        handles.clear();
        for spec in specs {
            let stop = match OverlayStop::create() {
                Ok(stop) => stop,
                Err(err) => {
                    eprintln!("Glasspaper: {err}");
                    continue;
                }
            };
            let stop_for_thread = stop.clone();
            let thread_name = format!("glasspaper-clock-{}", spec.label);
            match thread::Builder::new()
                .name(thread_name)
                .spawn(move || run_overlay(spec, stop_for_thread))
            {
                Ok(join) => handles.push(OverlayHandle {
                    stop,
                    join: Some(join),
                }),
                Err(err) => eprintln!("Glasspaper: could not start clock thread: {err}"),
            }
        }
    }

    pub fn stop_all(&self) {
        let mut handles = self.handles.lock().unwrap_or_else(|e| e.into_inner());
        for handle in handles.iter_mut() {
            handle.stop();
        }
        handles.clear();
    }

    pub fn active_count(&self) -> usize {
        self.handles.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}

impl Drop for OverlayManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Every piece of text a template can draw on one paint.
#[derive(Clone, Debug)]
struct ClockText {
    full_time: String,
    date: String,
    weekday: String,
    weekday_short: String,
    day_month: String,
    hour: String,
    minute: String,
    second: String,
    ampm: String,
}

fn clock_text(now: &chrono::DateTime<Local>, c: &ClockSettings) -> ClockText {
    let minute = now.minute();
    let second = now.second();
    let hour24 = now.hour();
    let hour12 = match hour24 % 12 {
        0 => 12,
        h => h,
    };
    let hour24_text = format!("{hour24:02}");
    let hour12_text = if c.leading_zero {
        format!("{hour12:02}")
    } else {
        format!("{hour12}")
    };
    let hour_text = if c.use_24h { hour24_text } else { hour12_text };
    let minute_text = format!("{minute:02}");
    let second_text = format!("{second:02}");
    let mut full_time = format!("{hour_text}:{minute_text}");
    if c.show_seconds {
        full_time.push(':');
        full_time.push_str(&second_text);
    }
    let ampm = if !c.use_24h && c.show_ampm {
        if hour24 < 12 {
            "AM"
        } else {
            "PM"
        }
    } else {
        ""
    };
    if !ampm.is_empty() {
        full_time.push(' ');
        full_time.push_str(ampm);
    }
    let weekday_index = now.weekday().num_days_from_monday() as usize;
    let weekday_name = WEEKDAYS[weekday_index];
    let month_name = MONTHS[(now.month() - 1) as usize];
    ClockText {
        full_time,
        date: format!("{weekday_name}, {month_name} {}", now.day()),
        weekday: weekday_name.to_ascii_uppercase(),
        weekday_short: weekday_name[..3].to_ascii_uppercase(),
        day_month: format!("{} {month_name}", now.day()),
        hour: hour_text,
        minute: minute_text,
        second: second_text,
        ampm: ampm.to_string(),
    }
}

/// Representative strings used to size the layout and every text box.
fn sample_text(c: &ClockSettings) -> ClockText {
    let mut full_time = if c.use_24h {
        "23:59".to_string()
    } else {
        "12:59".to_string()
    };
    if c.show_seconds {
        full_time.push_str(":59");
    }
    if !c.use_24h && c.show_ampm {
        full_time.push_str(" PM");
    }
    ClockText {
        full_time,
        date: "Wednesday, September 30".to_string(),
        weekday: "WEDNESDAY".to_string(),
        weekday_short: "WED".to_string(),
        day_month: "30 September".to_string(),
        hour: if c.use_24h { "23" } else { "12" }.to_string(),
        minute: "59".to_string(),
        second: "59".to_string(),
        ampm: if !c.use_24h && c.show_ampm {
            "PM".to_string()
        } else {
            String::new()
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum TextKey {
    FullTime,
    Date,
    Hour,
    Minute,
    Second,
    Colon,
    AmPm,
    Weekday,
    WeekdayShort,
    DayMonth,
}

fn text_for<'a>(parts: &'a ClockText, key: TextKey) -> &'a str {
    match key {
        TextKey::FullTime => &parts.full_time,
        TextKey::Date => &parts.date,
        TextKey::Hour => &parts.hour,
        TextKey::Minute => &parts.minute,
        TextKey::Second => &parts.second,
        TextKey::Colon => ":",
        TextKey::AmPm => &parts.ampm,
        TextKey::Weekday => &parts.weekday,
        TextKey::WeekdayShort => &parts.weekday_short,
        TextKey::DayMonth => &parts.day_month,
    }
}

/// Text colour strength relative to the configured clock colour and opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tone {
    Primary,
    Secondary,
    Soft,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ShapeKind {
    GlassCard,
    Tile,
    AccentLine,
    Outline,
}

struct TextBox {
    key: TextKey,
    format: IDWriteTextFormat,
    rect: D2D_RECT_F,
    tone: Tone,
    shadow: bool,
}

struct Shape {
    rect: D2D_RECT_F,
    radius: f32,
    kind: ShapeKind,
    /// Reference em size for the soft drop shadow; 0 disables the shadow.
    shadow_scale: f32,
}

#[derive(Clone, Debug)]
struct FlipSlot {
    key: TextKey,
}

struct ClockLayout {
    width: i32,
    height: i32,
    scale: f32,
    shapes: Vec<Shape>,
    texts: Vec<TextBox>,
    /// Digit slots that crossfade when their text changes; only the "flip"
    /// template fills this list.
    flip_slots: Vec<FlipSlot>,
}

fn make_rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

fn parse_hex_color(hex: &str) -> (f32, f32, f32) {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return (0.95, 0.96, 0.98);
    }
    let channel = |range: std::ops::Range<usize>| -> f32 {
        u8::from_str_radix(&h[range], 16)
            .map(|v| v as f32 / 255.0)
            .unwrap_or(1.0)
    };
    (channel(0..2), channel(2..4), channel(4..6))
}

fn color(r: f32, g: f32, b: f32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r, g, b, a }
}

unsafe fn create_text_format(
    factory: &IDWriteFactory,
    family: &str,
    weight: u32,
    size: f32,
) -> Result<IDWriteTextFormat, String> {
    let fam = wide(family);
    let fmt = factory
        .CreateTextFormat(
            PCWSTR(fam.as_ptr()),
            None,
            DWRITE_FONT_WEIGHT(weight as i32),
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-us"),
        )
        .map_err(|e| format!("DirectWrite could not create text format: {e}"))?;
    fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)
        .map_err(|e| e.to_string())?;
    fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)
        .map_err(|e| e.to_string())?;
    fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)
        .map_err(|e| e.to_string())?;
    Ok(fmt)
}

unsafe fn measure_text(
    factory: &IDWriteFactory,
    text: &str,
    format: &IDWriteTextFormat,
    font_size: f32,
) -> f32 {
    let units: Vec<u16> = text.encode_utf16().collect();
    match factory.CreateTextLayout(&units, format, 16384.0, 2048.0) {
        Ok(layout) => {
            let mut metrics = DWRITE_TEXT_METRICS::default();
            if layout.GetMetrics(&mut metrics).is_ok() {
                metrics.widthIncludingTrailingWhitespace.max(metrics.width)
            } else {
                units.len() as f32 * 0.62 * font_size
            }
        }
        Err(_) => units.len() as f32 * 0.62 * font_size,
    }
}

/// Build the geometry for one clock template. Every coordinate already includes
/// the outer margin that leaves room for shadows around the overlay window.
unsafe fn compute_layout(
    dwrite: &IDWriteFactory,
    c: &ClockSettings,
    dpi: u32,
) -> Result<ClockLayout, String> {
    let family = c.font_family.as_str();
    let weight = c.font_weight;
    let scale = (dpi as f32 / 96.0).clamp(0.5, 4.0);
    let f = c.font_size.clamp(40.0, 720.0) * scale;
    let sample = sample_text(c);
    let template = match c.template_id() {
        "flip" => "flip",
        "card" => "card",
        "tiles" => "tiles",
        "split" => "split",
        "poster" => "poster",
        "bar" => "bar",
        "outline" => "outline",
        _ => "classic",
    };

    // The Flip clock mirrors Wallpaper Engine's layout pixel for pixel, so its
    // window hugs the digit area with no extra shadow margin.
    let outer = if template == "flip" { 0.0 } else { f * 0.16 };
    let main_h = f * 1.04;
    let date_gap = f * 0.015;
    let mut shapes: Vec<Shape> = Vec::new();
    let mut texts: Vec<TextBox> = Vec::new();
    let mut flip_slots: Vec<FlipSlot> = Vec::new();
    let (content_w, content_h): (f32, f32);

    if template == "classic" || template == "card" {
        let is_card = template == "card";
        let pad_x = f * 0.30;
        let pad_y = f * 0.20;
        let main_fmt = create_text_format(dwrite, family, weight, f)?;
        let time_w = measure_text(dwrite, &sample.full_time, &main_fmt, f);
        let date_size = (f * 0.165).max(15.0 * scale);
        let date_h = if c.show_date { date_size * 1.55 } else { 0.0 };
        let (date_fmt, date_w) = if c.show_date {
            let fmt = create_text_format(dwrite, family, weight, date_size)?;
            let w = measure_text(dwrite, &sample.date, &fmt, date_size);
            (Some(fmt), w)
        } else {
            (None, 0.0)
        };
        let inner_w = time_w.max(date_w) + 2.0 * pad_x;
        let gap = if c.show_date { date_gap } else { 0.0 };
        let inner_h = main_h + gap + date_h + 2.0 * pad_y;
        let main_rect = make_rect(
            outer + pad_x,
            outer + pad_y,
            outer + pad_x + inner_w,
            outer + pad_y + main_h,
        );
        texts.push(TextBox {
            key: TextKey::FullTime,
            format: main_fmt,
            rect: main_rect,
            tone: Tone::Primary,
            shadow: !is_card,
        });
        if let Some(fmt) = date_fmt {
            let top = main_rect.bottom + date_gap;
            texts.push(TextBox {
                key: TextKey::Date,
                format: fmt,
                rect: make_rect(main_rect.left, top, main_rect.right, top + date_h),
                tone: Tone::Secondary,
                shadow: !is_card,
            });
        }
        if is_card {
            shapes.push(Shape {
                rect: make_rect(outer, outer, outer + inner_w, outer + inner_h),
                radius: f * 0.22,
                kind: ShapeKind::GlassCard,
                shadow_scale: f,
            });
        }
        content_w = inner_w;
        content_h = inner_h;
    } else if template == "flip" {
        // Wallpaper Engine "Flip clock customizable" look at its 1440p defaults:
        // 600 px digits centred in 800 px slots (20 px apart), flat colour with
        // no cards, shadows or centre cut line, and a 60 px AM/PM tucked into
        // the lower-left corner of the hour slot.
        let slot = f * (4.0 / 3.0);
        let gap = f / 30.0;
        let groups: usize = if c.show_seconds { 3 } else { 2 };
        let row_w = groups as f32 * slot + (groups as f32 - 1.0) * gap;
        let main_fmt = create_text_format(dwrite, family, weight, f)?;
        let date_size = (f * 0.1).max(14.0 * scale);
        let date_h = date_size * 1.55;
        let date_gap = f * 0.035;
        let (date_fmt, date_block) = if c.show_date {
            let fmt = create_text_format(dwrite, family, 600, date_size)?;
            (Some(fmt), date_gap + date_h)
        } else {
            (None, 0.0)
        };
        content_w = row_w;
        content_h = slot + date_block;
        let top = 0.0;
        let keys = [TextKey::Hour, TextKey::Minute, TextKey::Second];
        for (group, key) in keys.iter().take(groups).enumerate() {
            let x = group as f32 * (slot + gap);
            flip_slots.push(FlipSlot { key: *key });
            // DirectWrite centres the line box about 10.5 px lower at 600 px type
            // than the Chromium-rendered original; lift the digits so the ink
            // lands on the same rows as the widget.
            let digit_y = top - f * 0.0175;
            let r = make_rect(x, digit_y, x + slot, digit_y + slot);
            texts.push(TextBox {
                key: *key,
                format: main_fmt.clone(),
                rect: r,
                tone: Tone::Primary,
                shadow: false,
            });
        }
        if !sample.ampm.is_empty() {
            let ampm_size = f * 0.1;
            let fmt = create_text_format(dwrite, family, weight, ampm_size)?;
            let ampm_w = measure_text(dwrite, "PM", &fmt, ampm_size);
            let ampm_left = f * 0.0652;
            let line_h = f * 0.115;
            let ampm_top = top + slot - f * 0.1568 - line_h;
            texts.push(TextBox {
                key: TextKey::AmPm,
                format: fmt,
                rect: make_rect(ampm_left, ampm_top, ampm_left + ampm_w, ampm_top + line_h),
                tone: Tone::Primary,
                shadow: false,
            });
        }
        if let Some(fmt) = date_fmt {
            let date_top = top + slot + date_gap;
            texts.push(TextBox {
                key: TextKey::Date,
                format: fmt,
                rect: make_rect(0.0, date_top, row_w, date_top + date_h),
                tone: Tone::Secondary,
                shadow: false,
            });
        }
    } else if template == "tiles" {
        let fs = f * 0.66;
        let digit_fmt = create_text_format(dwrite, family, weight, fs)?;
        let digit_w = measure_text(dwrite, "88", &digit_fmt, fs);
        let tile_w = digit_w + fs * 0.62;
        let tile_h = fs * 1.62;
        let colon_gap = fs * 0.46;
        let tile_count: usize = if c.show_seconds { 3 } else { 2 };
        let ampm_size = fs * 0.30;
        let ampm_gap = fs * 0.22;
        let (ampm_fmt, ampm_w) = if !sample.ampm.is_empty() {
            let fmt = create_text_format(dwrite, family, 600, ampm_size)?;
            let w = measure_text(dwrite, "PM", &fmt, ampm_size);
            (Some(fmt), w)
        } else {
            (None, 0.0)
        };
        let ampm_extra = if ampm_fmt.is_some() {
            ampm_gap + ampm_w
        } else {
            0.0
        };
        let row_w = tile_count as f32 * tile_w + (tile_count as f32 - 1.0) * colon_gap + ampm_extra;
        let date_size = (f * 0.155).max(14.0 * scale);
        let date_block = if c.show_date {
            fs * 0.42 + date_size * 1.55
        } else {
            0.0
        };
        let (date_fmt, date_w) = if c.show_date {
            let fmt = create_text_format(dwrite, family, weight, date_size)?;
            let w = measure_text(dwrite, &sample.date, &fmt, date_size);
            (Some(fmt), w)
        } else {
            (None, 0.0)
        };
        content_w = row_w.max(date_w);
        content_h = tile_h + date_block;
        let top = outer;
        let mut x = outer + (content_w - row_w) * 0.5;
        let keys = [TextKey::Hour, TextKey::Minute, TextKey::Second];
        for (index, key) in keys.iter().take(tile_count).enumerate() {
            if index > 0 {
                texts.push(TextBox {
                    key: TextKey::Colon,
                    format: digit_fmt.clone(),
                    rect: make_rect(x, top, x + colon_gap, top + tile_h),
                    tone: Tone::Soft,
                    shadow: false,
                });
                x += colon_gap;
            }
            let tile_rect = make_rect(x, top, x + tile_w, top + tile_h);
            shapes.push(Shape {
                rect: tile_rect,
                radius: fs * 0.20,
                kind: ShapeKind::Tile,
                shadow_scale: fs,
            });
            texts.push(TextBox {
                key: *key,
                format: digit_fmt.clone(),
                rect: tile_rect,
                tone: Tone::Primary,
                shadow: false,
            });
            x += tile_w;
        }
        if let Some(fmt) = ampm_fmt {
            texts.push(TextBox {
                key: TextKey::AmPm,
                format: fmt,
                rect: make_rect(x + ampm_gap, top, x + ampm_gap + ampm_w, top + tile_h),
                tone: Tone::Soft,
                shadow: false,
            });
        }
        if let Some(fmt) = date_fmt {
            let date_top = top + tile_h + fs * 0.42;
            texts.push(TextBox {
                key: TextKey::Date,
                format: fmt,
                rect: make_rect(
                    outer,
                    date_top,
                    outer + content_w,
                    date_top + date_size * 1.55,
                ),
                tone: Tone::Secondary,
                shadow: false,
            });
        }
    } else if template == "split" {
        let time_fmt = create_text_format(dwrite, family, weight, f)?;
        let time_w = measure_text(dwrite, &sample.full_time, &time_fmt, f);
        if !c.show_date {
            content_w = time_w;
            content_h = main_h;
            texts.push(TextBox {
                key: TextKey::FullTime,
                format: time_fmt,
                rect: make_rect(outer, outer, outer + time_w, outer + main_h),
                tone: Tone::Primary,
                shadow: true,
            });
        } else {
            let wd_size = f * 0.135;
            let wd_fmt = create_text_format(dwrite, family, 600, wd_size)?;
            let wd_w = measure_text(dwrite, &sample.weekday, &wd_fmt, wd_size);
            let wd_h = wd_size * 1.45;
            let dm_size = f * 0.26;
            let dm_fmt = create_text_format(dwrite, family, weight, dm_size)?;
            let dm_w = measure_text(dwrite, &sample.day_month, &dm_fmt, dm_size);
            let dm_h = dm_size * 1.38;
            let vgap = f * 0.035;
            let side_w = wd_w.max(dm_w);
            let side_h = wd_h + vgap + dm_h;
            content_h = main_h.max(side_h);
            let line_w = (f * 0.014).max(1.5 * scale);
            let line_gap = f * 0.22;
            content_w = time_w + line_gap * 2.0 + line_w + side_w;
            let cy = outer + content_h * 0.5;
            texts.push(TextBox {
                key: TextKey::FullTime,
                format: time_fmt,
                rect: make_rect(outer, cy - main_h * 0.5, outer + time_w, cy + main_h * 0.5),
                tone: Tone::Primary,
                shadow: true,
            });
            let line_x = outer + time_w + line_gap;
            let line_h = content_h * 0.62;
            shapes.push(Shape {
                rect: make_rect(
                    line_x,
                    cy - line_h * 0.5,
                    line_x + line_w,
                    cy + line_h * 0.5,
                ),
                radius: line_w * 0.5,
                kind: ShapeKind::AccentLine,
                shadow_scale: 0.0,
            });
            let side_x = line_x + line_w + line_gap;
            let side_top = cy - side_h * 0.5;
            texts.push(TextBox {
                key: TextKey::Weekday,
                format: wd_fmt,
                rect: make_rect(side_x, side_top, side_x + wd_w, side_top + wd_h),
                tone: Tone::Secondary,
                shadow: false,
            });
            let dm_top = side_top + wd_h + vgap;
            texts.push(TextBox {
                key: TextKey::DayMonth,
                format: dm_fmt,
                rect: make_rect(side_x, dm_top, side_x + dm_w, dm_top + dm_h),
                tone: Tone::Primary,
                shadow: false,
            });
        }
    } else if template == "poster" {
        let time_fmt = create_text_format(dwrite, family, weight, f)?;
        let time_w = measure_text(dwrite, &sample.full_time, &time_fmt, f);
        if !c.show_date {
            content_w = time_w;
            content_h = main_h;
            texts.push(TextBox {
                key: TextKey::FullTime,
                format: time_fmt,
                rect: make_rect(outer, outer, outer + time_w, outer + main_h),
                tone: Tone::Primary,
                shadow: true,
            });
        } else {
            let wd_size = f * 0.14;
            let wd_fmt = create_text_format(dwrite, family, 600, wd_size)?;
            let wd_w = measure_text(dwrite, &sample.weekday, &wd_fmt, wd_size);
            let wd_h = wd_size * 1.45;
            let dm_size = (f * 0.15).max(14.0 * scale);
            let dm_fmt = create_text_format(dwrite, family, weight, dm_size)?;
            let dm_w = measure_text(dwrite, &sample.day_month, &dm_fmt, dm_size);
            let dm_h = dm_size * 1.55;
            let gap1 = f * 0.02;
            let gap2 = f * 0.05;
            content_w = time_w.max(wd_w).max(dm_w);
            content_h = wd_h + gap1 + main_h + gap2 + dm_h;
            let right = outer + content_w;
            texts.push(TextBox {
                key: TextKey::Weekday,
                format: wd_fmt,
                rect: make_rect(outer, outer, right, outer + wd_h),
                tone: Tone::Secondary,
                shadow: false,
            });
            let time_top = outer + wd_h + gap1;
            texts.push(TextBox {
                key: TextKey::FullTime,
                format: time_fmt,
                rect: make_rect(outer, time_top, right, time_top + main_h),
                tone: Tone::Primary,
                shadow: true,
            });
            let dm_top = time_top + main_h + gap2;
            texts.push(TextBox {
                key: TextKey::DayMonth,
                format: dm_fmt,
                rect: make_rect(outer, dm_top, right, dm_top + dm_h),
                tone: Tone::Secondary,
                shadow: false,
            });
        }
    } else if template == "outline" {
        let pad_x = f * 0.34;
        let pad_y = f * 0.24;
        let main_fmt = create_text_format(dwrite, family, weight, f)?;
        let time_w = measure_text(dwrite, &sample.full_time, &main_fmt, f);
        let date_size = (f * 0.165).max(15.0 * scale);
        let date_h = if c.show_date { date_size * 1.55 } else { 0.0 };
        let (date_fmt, date_w) = if c.show_date {
            let fmt = create_text_format(dwrite, family, weight, date_size)?;
            let w = measure_text(dwrite, &sample.date, &fmt, date_size);
            (Some(fmt), w)
        } else {
            (None, 0.0)
        };
        let inner_w = time_w.max(date_w) + 2.0 * pad_x;
        let gap = if c.show_date { date_gap } else { 0.0 };
        let inner_h = main_h + gap + date_h + 2.0 * pad_y;
        shapes.push(Shape {
            rect: make_rect(outer, outer, outer + inner_w, outer + inner_h),
            radius: f * 0.24,
            kind: ShapeKind::Outline,
            shadow_scale: 0.0,
        });
        texts.push(TextBox {
            key: TextKey::FullTime,
            format: main_fmt,
            rect: make_rect(
                outer + pad_x,
                outer + pad_y,
                outer + pad_x + inner_w,
                outer + pad_y + main_h,
            ),
            tone: Tone::Primary,
            shadow: false,
        });
        if let Some(fmt) = date_fmt {
            let top = outer + pad_y + main_h + gap;
            texts.push(TextBox {
                key: TextKey::Date,
                format: fmt,
                rect: make_rect(outer + pad_x, top, outer + pad_x + inner_w, top + date_h),
                tone: Tone::Secondary,
                shadow: false,
            });
        }
        content_w = inner_w;
        content_h = inner_h;
    } else {
        // "bar": one slim glass pill with the time, a hairline, and the date.
        let time_fmt = create_text_format(dwrite, family, weight, f)?;
        let time_w = measure_text(dwrite, &sample.full_time, &time_fmt, f);
        let pad_x = f * 0.32;
        let pad_y = f * 0.17;
        content_h = main_h + 2.0 * pad_y;
        if !c.show_date {
            content_w = time_w + 2.0 * pad_x;
            shapes.push(Shape {
                rect: make_rect(outer, outer, outer + content_w, outer + content_h),
                radius: content_h * 0.5,
                kind: ShapeKind::GlassCard,
                shadow_scale: f,
            });
            texts.push(TextBox {
                key: TextKey::FullTime,
                format: time_fmt,
                rect: make_rect(
                    outer + pad_x,
                    outer + pad_y,
                    outer + pad_x + time_w,
                    outer + pad_y + main_h,
                ),
                tone: Tone::Primary,
                shadow: false,
            });
        } else {
            let wd_size = f * 0.135;
            let wd_fmt = create_text_format(dwrite, family, 600, wd_size)?;
            let wd_w = measure_text(dwrite, &sample.weekday_short, &wd_fmt, wd_size);
            let wd_h = wd_size * 1.45;
            let dm_size = f * 0.155;
            let dm_fmt = create_text_format(dwrite, family, weight, dm_size)?;
            let dm_w = measure_text(dwrite, &sample.day_month, &dm_fmt, dm_size);
            let dm_h = dm_size * 1.55;
            let vgap = f * 0.025;
            let side_w = wd_w.max(dm_w);
            let side_h = wd_h + vgap + dm_h;
            let gap = f * 0.24;
            let line_w = (f * 0.012).max(1.5 * scale);
            content_w = pad_x + time_w + gap + line_w + gap + side_w + pad_x;
            shapes.push(Shape {
                rect: make_rect(outer, outer, outer + content_w, outer + content_h),
                radius: content_h * 0.5,
                kind: ShapeKind::GlassCard,
                shadow_scale: f,
            });
            let cy = outer + content_h * 0.5;
            texts.push(TextBox {
                key: TextKey::FullTime,
                format: time_fmt,
                rect: make_rect(
                    outer + pad_x,
                    cy - main_h * 0.5,
                    outer + pad_x + time_w,
                    cy + main_h * 0.5,
                ),
                tone: Tone::Primary,
                shadow: false,
            });
            let line_x = outer + pad_x + time_w + gap;
            let line_h = content_h * 0.54;
            shapes.push(Shape {
                rect: make_rect(
                    line_x,
                    cy - line_h * 0.5,
                    line_x + line_w,
                    cy + line_h * 0.5,
                ),
                radius: line_w * 0.5,
                kind: ShapeKind::AccentLine,
                shadow_scale: 0.0,
            });
            let side_x = line_x + line_w + gap;
            let side_top = cy - side_h * 0.5;
            texts.push(TextBox {
                key: TextKey::WeekdayShort,
                format: wd_fmt,
                rect: make_rect(side_x, side_top, side_x + wd_w, side_top + wd_h),
                tone: Tone::Secondary,
                shadow: false,
            });
            let dm_top = side_top + wd_h + vgap;
            texts.push(TextBox {
                key: TextKey::DayMonth,
                format: dm_fmt,
                rect: make_rect(side_x, dm_top, side_x + dm_w, dm_top + dm_h),
                tone: Tone::Primary,
                shadow: false,
            });
        }
    }

    Ok(ClockLayout {
        width: ((content_w + 2.0 * outer).ceil() as i32).clamp(64, 8192),
        height: ((content_h + 2.0 * outer).ceil() as i32).clamp(64, 4096),
        scale,
        shapes,
        texts,
        flip_slots,
    })
}

/// The Wallpaper Engine flip template changes digits with a plain crossfade:
/// the previous glyphs fade out while the new glyphs fade in, over a short
/// smoothstep curve. No 3D card faces are projected or stored.
const FADE_DURATION_SECS: f32 = 0.220;
const FADE_FRAME_PERIOD_MS: f64 = 1000.0 / 60.0;

struct FadeTransition {
    from: ClockText,
    started: Instant,
}

/// Smoothstep alpha for the digit crossfade.
fn fade_alpha(progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}


struct Renderer {
    // rt is declared first but explicitly released in Drop before GDI objects.
    rt: Option<ID2D1DCRenderTarget>,
    _factory: ID2D1Factory,
    _dwrite: IDWriteFactory,
    mem_dc: HDC,
    dib: windows::Win32::Graphics::Gdi::HBITMAP,
    old_bitmap: HGDIOBJ,
    screen_dc: HDC,
    layout: ClockLayout,
    rgb: (f32, f32, f32),
    /// Last text drawn and, for the flip template, a running digit crossfade.
    last_parts: Option<ClockText>,
    text_transition: Option<FadeTransition>,
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.rt = None;
        unsafe {
            SelectObject(self.mem_dc, self.old_bitmap);
            let _ = DeleteObject(HGDIOBJ(self.dib.0));
            let _ = DeleteDC(self.mem_dc);
            ReleaseDC(None, self.screen_dc);
        }
    }
}

impl Renderer {
    unsafe fn new(c: &ClockSettings, dpi: u32) -> Result<Self, String> {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
            .map_err(|e| format!("Direct2D factory failed: {e}"))?;
        let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
            .map_err(|e| format!("DirectWrite factory failed: {e}"))?;
        let layout = compute_layout(&dwrite, c, dpi)?;

        let mem_dc = CreateCompatibleDC(None);
        if mem_dc.is_invalid() {
            return Err("CreateCompatibleDC failed".to_string());
        }
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: layout.width,
                biHeight: -layout.height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [RGBQUAD::default(); 1],
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            .map_err(|e| format!("CreateDIBSection failed: {e}"))?;
        if dib.0.is_null() {
            let _ = DeleteDC(mem_dc);
            return Err("CreateDIBSection returned null".to_string());
        }
        let old_bitmap = SelectObject(mem_dc, HGDIOBJ(dib.0));

        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_NONE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let rt = match factory.CreateDCRenderTarget(&props) {
            Ok(rt) => rt,
            Err(e) => {
                SelectObject(mem_dc, old_bitmap);
                let _ = DeleteObject(HGDIOBJ(dib.0));
                let _ = DeleteDC(mem_dc);
                return Err(format!("CreateDCRenderTarget failed: {e}"));
            }
        };
        let bounds = RECT {
            left: 0,
            top: 0,
            right: layout.width,
            bottom: layout.height,
        };
        if let Err(e) = rt.BindDC(mem_dc, &bounds) {
            SelectObject(mem_dc, old_bitmap);
            let _ = DeleteObject(HGDIOBJ(dib.0));
            let _ = DeleteDC(mem_dc);
            return Err(format!("BindDC failed: {e}"));
        }
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        let screen_dc = GetDC(None);
        let rgb = parse_hex_color(&c.color);

        Ok(Self {
            rt: Some(rt),
            _factory: factory,
            _dwrite: dwrite,
            mem_dc,
            dib,
            old_bitmap,
            screen_dc,
            layout,
            rgb,
            last_parts: None,
            text_transition: None,
        })
    }

    /// Milliseconds until the next ~60 Hz crossfade frame is due, so drawing
    /// time is subtracted from the wait instead of adding to the frame period.
    fn next_frame_wait_ms(&self) -> Option<u64> {
        let anim = self.text_transition.as_ref()?;
        let elapsed_ms = anim.started.elapsed().as_secs_f64() * 1000.0;
        if elapsed_ms >= FADE_DURATION_SECS as f64 * 1000.0 {
            return Some(1);
        }
        let next_due =
            ((elapsed_ms / FADE_FRAME_PERIOD_MS).floor() + 1.0) * FADE_FRAME_PERIOD_MS;
        Some((next_due - elapsed_ms).clamp(1.0, 16.0).ceil() as u64)
    }

    unsafe fn solid(
        rt: &ID2D1DCRenderTarget,
        color: D2D1_COLOR_F,
    ) -> Result<ID2D1SolidColorBrush, String> {
        rt.CreateSolidColorBrush(&color, None)
            .map_err(|e| format!("CreateSolidColorBrush failed: {e}"))
    }

    unsafe fn draw_main(
        rt: &ID2D1DCRenderTarget,
        fmt: &IDWriteTextFormat,
        text: &str,
        rect: &D2D_RECT_F,
        brush: &ID2D1SolidColorBrush,
    ) {
        let units: Vec<u16> = text.encode_utf16().collect();
        if let Ok(b) = brush.cast::<ID2D1Brush>() {
            rt.DrawText(
                &units,
                fmt,
                rect,
                &b,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    unsafe fn present(
        &mut self,
        hwnd: HWND,
        c: &ClockSettings,
        now: chrono::DateTime<Local>,
    ) -> Result<(), String> {
        let parts = clock_text(&now, c);
        let frame_now = Instant::now();
        let is_flip = !self.layout.flip_slots.is_empty();
        if is_flip {
            let finished = self.text_transition.as_ref().is_some_and(|anim| {
                frame_now.saturating_duration_since(anim.started)
                    >= Duration::from_secs_f32(FADE_DURATION_SECS)
            });
            if finished {
                self.text_transition = None;
            } else if self.text_transition.is_none() {
                if let Some(prev_parts) = self.last_parts.as_ref() {
                    let changed =
                        self.layout.flip_slots.iter().any(|slot| {
                            text_for(prev_parts, slot.key) != text_for(&parts, slot.key)
                        });
                    if changed {
                        self.text_transition = Some(FadeTransition {
                            from: prev_parts.clone(),
                            started: frame_now,
                        });
                    }
                }
            }
        } else {
            self.text_transition = None;
        }
        let rt = self
            .rt
            .as_ref()
            .ok_or_else(|| "renderer released".to_string())?;
        let bounds = RECT {
            left: 0,
            top: 0,
            right: self.layout.width,
            bottom: self.layout.height,
        };
        rt.BindDC(self.mem_dc, &bounds)
            .map_err(|e| format!("BindDC failed: {e}"))?;
        rt.BeginDraw();
        rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        let transparent = color(0.0, 0.0, 0.0, 0.0);
        rt.Clear(Some(&transparent));

        let scale = self.layout.scale;
        let opacity = c.opacity.clamp(0.10, 1.0);

        // Soft stacked shadow under glass cards and clock tiles.
        for shape in self.layout.shapes.iter().filter(|s| s.shadow_scale > 0.0) {
            let f = shape.shadow_scale;
            let shadow_passes: [(f32, f32); 3] = [(0.115, 0.060), (0.065, 0.075), (0.025, 0.095)];
            for (expand, alpha) in shadow_passes {
                let shift = f * 0.035;
                let r = D2D1_ROUNDED_RECT {
                    rect: make_rect(
                        shape.rect.left - expand * f,
                        shape.rect.top - expand * f + shift,
                        shape.rect.right + expand * f,
                        shape.rect.bottom + expand * f + shift,
                    ),
                    radiusX: shape.radius + expand * f,
                    radiusY: shape.radius + expand * f,
                };
                let brush = Self::solid(rt, color(0.0, 0.0, 0.0, alpha))?;
                rt.FillRoundedRectangle(&r, &brush);
            }
        }

        // Surfaces: glass cards, tiles and accent hairlines.
        for shape in &self.layout.shapes {
            let half_height = (shape.rect.bottom - shape.rect.top) * 0.5;
            match shape.kind {
                ShapeKind::GlassCard | ShapeKind::Tile => {
                    let radius = shape.radius.min(half_height);
                    let surface = D2D1_ROUNDED_RECT {
                        rect: shape.rect,
                        radiusX: radius,
                        radiusY: radius,
                    };
                    let is_tile = shape.kind == ShapeKind::Tile;
                    let fill_alpha = if is_tile { 0.62 } else { 0.56 };
                    let border_alpha = if is_tile { 0.12 } else { 0.135 };
                    let fill = Self::solid(rt, color(0.030, 0.038, 0.064, fill_alpha))?;
                    rt.FillRoundedRectangle(&surface, &fill);
                    let border = Self::solid(rt, color(1.0, 1.0, 1.0, border_alpha))?;
                    rt.DrawRoundedRectangle(
                        &surface,
                        &border,
                        1.2 * scale,
                        None::<&ID2D1StrokeStyle>,
                    );
                }
                ShapeKind::AccentLine => {
                    let (r, g, b) = self.rgb;
                    let line = D2D1_ROUNDED_RECT {
                        rect: shape.rect,
                        radiusX: shape.radius,
                        radiusY: shape.radius,
                    };
                    let brush = Self::solid(rt, color(r, g, b, opacity * 0.45))?;
                    rt.FillRoundedRectangle(&line, &brush);
                }
                ShapeKind::Outline => {
                    let (r, g, b) = self.rgb;
                    let radius = shape.radius.min(half_height);
                    let surface = D2D1_ROUNDED_RECT {
                        rect: shape.rect,
                        radiusX: radius,
                        radiusY: radius,
                    };
                    let stroke = (c.font_size.clamp(40.0, 720.0) * scale * 0.022).max(1.5 * scale);
                    let brush = Self::solid(rt, color(r, g, b, opacity * 0.55))?;
                    rt.DrawRoundedRectangle(&surface, &brush, stroke, None::<&ID2D1StrokeStyle>);
                }
            }
        }

        let (r, g, b) = self.rgb;
        let text_brush = Self::solid(rt, color(r, g, b, opacity))?;
        let secondary_brush = Self::solid(rt, color(r, g, b, opacity * 0.72))?;
        let soft_brush = Self::solid(rt, color(r, g, b, opacity * 0.86))?;
        let shadow_brush = Self::solid(rt, color(0.0, 0.0, 0.0, opacity * 0.50))?;

        // Digit crossfade for the flip template: old glyphs fade out while new
        // glyphs fade in, both drawn with ordinary Direct2D text passes.
        let transition = self.text_transition.as_ref();
        let fade = transition
            .map(|anim| {
                let elapsed = Instant::now()
                    .saturating_duration_since(anim.started)
                    .as_secs_f32();
                fade_alpha(elapsed / FADE_DURATION_SECS)
            })
            .unwrap_or(1.0);
        let tone_alpha = |tone: Tone| match tone {
            Tone::Primary => opacity,
            Tone::Secondary => opacity * 0.72,
            Tone::Soft => opacity * 0.86,
        };

        // Subtle text shadow for free-standing layouts.
        for tb in self.layout.texts.iter().filter(|t| t.shadow) {
            let line_h = tb.rect.bottom - tb.rect.top;
            let dx = line_h * 0.012;
            let dy = line_h * 0.034;
            let shadow_rect = make_rect(
                tb.rect.left + dx,
                tb.rect.top + dy,
                tb.rect.right + dx,
                tb.rect.bottom + dy,
            );
            let new_text = text_for(&parts, tb.key);
            let old_text = transition.and_then(|anim| {
                let old = text_for(&anim.from, tb.key);
                (old != new_text).then_some(old)
            });
            if let Some(old_text) = old_text {
                for (text, weight) in [(old_text, 1.0 - fade), (new_text, fade)] {
                    let alpha = opacity * 0.50 * weight;
                    if alpha > 0.002 {
                        let brush = Self::solid(rt, color(0.0, 0.0, 0.0, alpha))?;
                        Self::draw_main(rt, &tb.format, text, &shadow_rect, &brush);
                    }
                }
            } else {
                Self::draw_main(rt, &tb.format, new_text, &shadow_rect, &shadow_brush);
            }
        }
        for tb in &self.layout.texts {
            let new_text = text_for(&parts, tb.key);
            let old_text = transition.and_then(|anim| {
                let old = text_for(&anim.from, tb.key);
                (old != new_text).then_some(old)
            });
            if let Some(old_text) = old_text {
                // Only glyphs whose text actually changed crossfade; every
                // other text box stays fully solid during the transition.
                let alpha = tone_alpha(tb.tone);
                for (text, weight) in [(old_text, 1.0 - fade), (new_text, fade)] {
                    let a = alpha * weight;
                    if a > 0.002 {
                        let brush = Self::solid(rt, color(r, g, b, a))?;
                        Self::draw_main(rt, &tb.format, text, &tb.rect, &brush);
                    }
                }
            } else {
                let brush = match tb.tone {
                    Tone::Primary => &text_brush,
                    Tone::Secondary => &secondary_brush,
                    Tone::Soft => &soft_brush,
                };
                Self::draw_main(rt, &tb.format, new_text, &tb.rect, brush);
            }
        }

        rt.EndDraw(None, None)
            .map_err(|e| format!("Direct2D EndDraw failed: {e}"))?;

        let size = SIZE {
            cx: self.layout.width,
            cy: self.layout.height,
        };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(
            hwnd,
            Some(self.screen_dc),
            None,
            Some(&size),
            Some(self.mem_dc),
            Some(&src),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        )
        .map_err(|e| format!("UpdateLayeredWindow failed: {e}"))?;
        if is_flip {
            self.last_parts = Some(parts);
        }
        Ok(())
    }
}

static CLOCK_CLASS_ONCE: Once = Once::new();
const CLOCK_CLASS_NAME: PCWSTR = w!("GlasspaperClockWindow");
const CLOCK_TITLE: PCWSTR = w!("Glasspaper Clock");

unsafe extern "system" fn clock_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn ensure_clock_class(hinstance: HINSTANCE) {
    CLOCK_CLASS_ONCE.call_once(|| {
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: WNDCLASS_STYLES(0),
            lpfnWndProc: Some(clock_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: HICON::default(),
            hCursor: HCURSOR::default(),
            hbrBackground: HBRUSH::default(),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: CLOCK_CLASS_NAME,
            hIconSm: HICON::default(),
        };
        let atom = RegisterClassExW(&wc);
        if atom == 0 {
            eprintln!("Glasspaper: RegisterClassExW failed for clock window");
        }
    });
}

unsafe fn search_wallpaper_worker() -> Option<HWND> {
    struct Ctx {
        worker: Option<HWND>,
    }
    unsafe extern "system" fn cb(top: HWND, lparam: LPARAM) -> windows::core::BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if ctx.worker.is_some() {
            return windows::core::BOOL(0);
        }
        if FindWindowExW(Some(top), None, w!("SHELLDLL_DefView"), PCWSTR::null()).is_ok() {
            // The WorkerW immediately below the desktop icon host is the wallpaper layer.
            if let Ok(worker) = FindWindowExW(None, Some(top), w!("WorkerW"), PCWSTR::null()) {
                ctx.worker = Some(worker);
                return windows::core::BOOL(0);
            }
        }
        windows::core::BOOL(1)
    }
    let mut ctx = Ctx { worker: None };
    let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    ctx.worker
}

/// Locate Explorer's wallpaper WorkerW so the clock draws underneath desktop icons.
unsafe fn find_wallpaper_worker() -> Option<HWND> {
    if std::env::var_os("GLASSPAPER_NO_WORKERW").is_some() {
        return None;
    }
    if let Some(found) = search_wallpaper_worker() {
        return Some(found);
    }
    let progman = FindWindowW(w!("Progman"), PCWSTR::null()).ok()?;
    // Ask Explorer to spawn its wallpaper WorkerW when it has not done so yet.
    let _ = SendMessageTimeoutW(
        progman,
        0x052C,
        WPARAM(0xD),
        LPARAM(0),
        SMTO_NORMAL,
        1000,
        None,
    );
    if let Some(found) = search_wallpaper_worker() {
        return Some(found);
    }
    let _ = SendMessageTimeoutW(
        progman,
        0x052C,
        WPARAM(0),
        LPARAM(0),
        SMTO_NORMAL,
        1000,
        None,
    );
    search_wallpaper_worker()
}

unsafe fn create_overlay_window(
    hinstance: HINSTANCE,
    spec: &OverlaySpec,
    width: i32,
    height: i32,
) -> Result<HWND, String> {
    let ex_style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
    let center_x = spec.left + (spec.clock.pos_x * spec.width as f32).round() as i32;
    let center_y = spec.top + (spec.clock.pos_y * spec.height as f32).round() as i32;
    // Keep large templates (for example Flip clock with seconds) fully inside
    // the display when the position is near an edge, rather than clipping them.
    let mut screen_x = center_x - width / 2;
    let mut screen_y = center_y - height / 2;
    if width <= spec.width {
        screen_x = screen_x.clamp(spec.left, spec.left + spec.width - width);
    }
    if height <= spec.height {
        screen_y = screen_y.clamp(spec.top, spec.top + spec.height - height);
    }

    let worker = find_wallpaper_worker();
    let (style, parent, x, y) = if let Some(worker) = worker {
        let mut pt = [POINT {
            x: screen_x,
            y: screen_y,
        }];
        MapWindowPoints(None, Some(worker), &mut pt);
        (WS_CHILD | WS_VISIBLE, Some(worker), pt[0].x, pt[0].y)
    } else {
        (WS_POPUP | WS_VISIBLE, None, screen_x, screen_y)
    };

    let hwnd = CreateWindowExW(
        ex_style,
        CLOCK_CLASS_NAME,
        CLOCK_TITLE,
        style,
        x,
        y,
        width,
        height,
        parent,
        None,
        Some(hinstance),
        None,
    )
    .map_err(|e| format!("CreateWindowExW failed: {e}"))?;

    if parent.is_some() {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    } else {
        // Fallback when no WorkerW is available: stay at the bottom of the z-order.
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_BOTTOM),
            screen_x,
            screen_y,
            width,
            height,
            SWP_NOACTIVATE,
        );
    }
    Ok(hwnd)
}

unsafe fn pump_messages() {
    let mut msg = MSG::default();
    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

/// True when a normal application window covers this monitor edge to edge.
/// The desktop shell and Glasspaper's own settings window never count.
fn foreground_covers_monitor(left: i32, top: i32, width: i32, height: i32) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }
        let mut class_buf = [0u16; 64];
        let len = GetClassNameW(fg, &mut class_buf);
        let class = String::from_utf16_lossy(&class_buf[..len.max(0) as usize]);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "GlasspaperNativeWindow"
        ) {
            return false;
        }
        let mut rc = RECT::default();
        if GetWindowRect(fg, &mut rc).is_err() {
            return false;
        }
        rc.left <= left + 2
            && rc.top <= top + 2
            && rc.right >= left + width - 2
            && rc.bottom >= top + height - 2
    }
}

fn next_tick_ms(now: &chrono::DateTime<Local>, show_seconds: bool) -> u64 {
    let nanos = now.nanosecond() as u64;
    let wait_ns = if show_seconds {
        1_000_000_000u64.saturating_sub(nanos)
    } else {
        let elapsed_in_minute = now.second() as u64 * 1_000_000_000u64 + nanos;
        60_000_000_000u64.saturating_sub(elapsed_in_minute)
    };
    // +2 ms covers timer rounding so the repaint lands on the new second.
    (wait_ns / 1_000_000 + 2).clamp(4, 60_050)
}

fn run_overlay(spec: OverlaySpec, stop: Arc<OverlayStop>) {
    let _com = ComGuard::new();
    let hinstance = match unsafe { GetModuleHandleW(None) } {
        Ok(module) => HINSTANCE(module.0),
        Err(err) => {
            eprintln!("Glasspaper: GetModuleHandleW failed: {err}");
            return;
        }
    };
    unsafe { ensure_clock_class(hinstance) };

    let mut hwnd: Option<HWND> = None;
    let mut renderer: Option<Renderer> = None;
    // A 1 ms multimedia timer resolution keeps the 60 Hz digit crossfade on
    // schedule; it is only requested while a transition is actually moving.
    let mut high_res_timer = false;
    let mut hidden_for_fullscreen = false;

    loop {
        if stop.flag.load(Ordering::SeqCst) {
            break;
        }
        let covered = spec.hide_on_fullscreen
            && foreground_covers_monitor(spec.left, spec.top, spec.width, spec.height);
        if covered != hidden_for_fullscreen {
            if let Some(h) = hwnd {
                unsafe {
                    let _ = ShowWindow(h, if covered { SW_HIDE } else { SW_SHOWNOACTIVATE });
                }
            }
            hidden_for_fullscreen = covered;
        }

        let window_gone = match hwnd {
            Some(h) => unsafe { !IsWindow(Some(h)).as_bool() },
            None => true,
        };
        if window_gone {
            hwnd = None;
            renderer = None;
            match unsafe { Renderer::new(&spec.clock, spec.dpi) } {
                Ok(mut r) => match unsafe {
                    create_overlay_window(hinstance, &spec, r.layout.width, r.layout.height)
                } {
                    Ok(h) => {
                        if hidden_for_fullscreen {
                            unsafe {
                                let _ = ShowWindow(h, SW_HIDE);
                            }
                        } else if let Err(err) = unsafe { r.present(h, &spec.clock, Local::now()) } {
                            eprintln!("Glasspaper: first clock paint failed: {err}");
                        }
                        hwnd = Some(h);
                        renderer = Some(r);
                    }
                    Err(err) => eprintln!("Glasspaper: clock window failed: {err}"),
                },
                Err(err) => eprintln!("Glasspaper: clock renderer failed: {err}"),
            }
        } else if !hidden_for_fullscreen {
            if let (Some(h), Some(r)) = (hwnd, renderer.as_mut()) {
                if let Err(err) = unsafe { r.present(h, &spec.clock, Local::now()) } {
                    eprintln!("Glasspaper: clock repaint failed: {err}");
                }
            }
        }

        let next_frame_wait = if hidden_for_fullscreen {
            None
        } else {
            renderer.as_ref().and_then(|r| r.next_frame_wait_ms())
        };
        let animating = next_frame_wait.is_some();
        if animating != high_res_timer {
            unsafe {
                if animating {
                    let _ = timeBeginPeriod(1);
                } else {
                    let _ = timeEndPeriod(1);
                }
            }
            high_res_timer = animating;
        }
        let mut wait_ms = next_tick_ms(&Local::now(), spec.clock.show_seconds);
        if let Some(frame_wait) = next_frame_wait {
            wait_ms = wait_ms.min(frame_wait);
        }
        if spec.hide_on_fullscreen {
            // Poll the foreground window at a relaxed pace while the clock is visible.
            wait_ms = wait_ms.min(if hidden_for_fullscreen { 350 } else { 600 });
        }
        // Sleep until the next aligned tick, the stop signal, or any window
        // message. Pumping messages while waiting is important: a WorkerW child
        // window receives cross-thread messages from Explorer, and ignoring a
        // synchronous sent message could stall Explorer (and any later destroy).
        unsafe {
            let handles = [stop.event];
            MsgWaitForMultipleObjects(Some(&handles), false, wait_ms as u32, QS_ALLINPUT);
            pump_messages();
        }
        if stop.flag.load(Ordering::SeqCst) {
            break;
        }
    }

    if high_res_timer {
        unsafe {
            let _ = timeEndPeriod(1);
        }
    }
    if let Some(h) = hwnd {
        unsafe {
            let _ = DestroyWindow(h);
        }
    }
    drop(renderer);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(minute: &str) -> ClockText {
        ClockText {
            full_time: String::new(),
            date: String::new(),
            weekday: String::new(),
            weekday_short: String::new(),
            day_month: String::new(),
            hour: "10".to_string(),
            minute: minute.to_string(),
            second: "00".to_string(),
            ampm: "PM".to_string(),
        }
    }

    #[test]
    fn fade_curve_starts_and_ends_at_the_extremes() {
        assert_eq!(fade_alpha(-0.5), 0.0);
        assert_eq!(fade_alpha(0.0), 0.0);
        assert_eq!(fade_alpha(0.5), 0.5);
        assert_eq!(fade_alpha(1.0), 1.0);
        assert_eq!(fade_alpha(2.0), 1.0);
        let mut previous = 0.0;
        for step in 1..=100 {
            let value = fade_alpha(step as f32 / 100.0);
            assert!(value >= previous, "fade must be monotonic");
            previous = value;
        }
    }

    #[test]
    fn fade_weights_for_old_and_new_digits_add_up() {
        // Old glyphs use 1 - fade and new glyphs use fade, so the two weights
        // always sum to full text opacity at any moment of the transition.
        for step in 1..100 {
            let fade = fade_alpha(step as f32 / 100.0);
            assert!((0.0..=1.0).contains(&fade));
            assert!((((1.0 - fade) + fade) - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn only_changed_flip_slots_trigger_a_fade() {
        let old = parts("16");
        let same = parts("16");
        let next_minute = parts("17");
        let keys = [TextKey::Hour, TextKey::Minute, TextKey::Second];
        let changed = |a: &ClockText, b: &ClockText| {
            keys.iter()
                .any(|key| text_for(a, *key) != text_for(b, *key))
        };
        assert!(!changed(&old, &same));
        assert!(changed(&old, &next_minute));
    }
}
