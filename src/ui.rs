#![allow(dead_code)]
use crate::app::App;
use crate::gfx::*;
use crate::{hide_to_tray, toggle_maximize};
use crate::settings::{Backdrop, ClockSettings, DisplaySettings};
use chrono::{Datelike, Local, Timelike};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_U;
use windows::Win32::Graphics::Gdi::{InvalidateRect, ScreenToClient};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const SIDEBAR_W: f32 = 222.0;
pub const CONTENT_X: f32 = 253.0;
pub const CONTENT_W: f32 = 926.0;
pub const PAGE_SCROLLBAR_W: f32 = 8.0;
pub const PAGE_TOP: f32 = 26.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Displays,
    Clock,
    Profiles,
    General,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BgTab {
    Image,
    Solid,
    Gradient,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockFlag {
    Use24h,
    Seconds,
    Ampm,
    Date,
    LeadingZero,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Noop,
    Nav(Page),
    WinClose,
    WinMin,
    WinMax,
    SelectMonitor(String),
    ResetLayout,
    BgTab(BgTab),
    ChooseWallpaper(String),
    ClearWallpaper(String),
    RestoreOriginal(String),
    SetFit(String, String),
    BgSolid(String),
    BgSolidCustom,
    BgGradPreset(usize),
    BgGradFrom,
    BgGradTo,
    ToggleClock(String),
    OpenClock(String),
    PreviewMonitor(String),
    PickTemplate(usize),
    ClockFlag(ClockFlag),
    SetHour24(bool),
    Weight(u32),
    OpenFontPicker,
    PickFont(String),
    PosPreset(u8),
    ClockColorPreset(usize),
    ClockColorCustom,
    ProfileApply(String),
    ProfileUpdate(String),
    ProfileDelete(String),
    ProfileRename(String),
    SaveProfile,
    ToggleStartup,
    ToggleHideFullscreen,
    SetUiLanguage(String),
    ExportSetup,
    ImportSetup,
    ImportWe,
    OpenFolder,
    ModalConfirm,
    ModalCancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragKind {
    BgAngle,
    ClockMove,
    FontSize,
    Opacity,
    FontScroll,
    MonitorMove,
}

#[derive(Clone, Debug)]
pub struct Hit {
    pub rect: Rect,
    pub act: Act,
    pub drag: Option<DragKind>,
}

/// Stable keyboard/accessibility identity for a hit: the action plus which
/// occurrence of that action in the current view it is (some buttons repeat).
#[derive(Clone, Debug, PartialEq)]
pub struct FocusKey {
    pub act: Act,
    pub occurrence: usize,
}

pub(crate) fn focusable_keys(hits: &[Hit]) -> Vec<FocusKey> {
    let mut counts: Vec<(Act, usize)> = Vec::new();
    let mut out = Vec::new();
    for h in hits {
        // Count every hit of an action, including skipped no-op regions, so
        // occurrences match `key_for_hit_index` and `hit_index_for_key`.
        let occurrence = match counts.iter().position(|(a, _)| *a == h.act) {
            Some(i) => {
                counts[i].1 += 1;
                counts[i].1
            }
            None => {
                counts.push((h.act.clone(), 0));
                0
            }
        };
        let slider = matches!(h.drag, Some(DragKind::BgAngle | DragKind::FontSize | DragKind::Opacity));
        if (matches!(h.act, Act::Noop) && !slider) || h.rect.w < 2.0 || h.rect.h < 2.0 {
            continue;
        }
        out.push(FocusKey { act: h.act.clone(), occurrence });
    }
    out
}

pub(crate) fn hit_index_for_key(hits: &[Hit], key: &FocusKey) -> Option<usize> {
    let mut occurrence = 0usize;
    for (i, h) in hits.iter().enumerate() {
        if h.act == key.act {
            if occurrence == key.occurrence {
                return Some(i);
            }
            occurrence += 1;
        }
    }
    None
}

pub(crate) fn key_for_hit_index(hits: &[Hit], index: usize) -> Option<FocusKey> {
    let hit = hits.get(index)?;
    let slider = matches!(hit.drag, Some(DragKind::BgAngle | DragKind::FontSize | DragKind::Opacity));
    if (matches!(hit.act, Act::Noop) && !slider) || hit.rect.w < 2.0 || hit.rect.h < 2.0 {
        return None;
    }
    let occurrence = hits[..index].iter().filter(|h| h.act == hit.act).count();
    Some(FocusKey { act: hit.act.clone(), occurrence })
}

fn modal_tag(m: &Option<Modal>) -> u8 {
    match m {
        None => 0,
        Some(Modal::SaveProfile { .. }) => 1,
        Some(Modal::RenameProfile { .. }) => 2,
        Some(Modal::DeleteProfile { .. }) => 3,
        Some(Modal::FontPicker { .. }) => 4,
        Some(Modal::Message { .. }) => 5,
    }
}

#[derive(Clone, Debug)]
pub enum DragState {
    BgAngle { monitor: String },
    ClockMove { monitor: String },
    FontSize { start_x: f32, start_val: f32 },
    Opacity { start_x: f32, start_val: f32 },
    FontScroll { start_y: f32, start_scroll: f32 },
    MonitorMove {
        id: String,
        start_x: f32,
        start_y: f32,
        start_left: f32,
        start_top: f32,
        vx: f32,
        vy: f32,
        scale: f32,
        stage: Rect,
        tile_w: f32,
        tile_h: f32,
        moved: bool,
        cur_left: f32,
        cur_top: f32,
    },
}

#[derive(Clone, Debug)]
pub enum Modal {
    SaveProfile { name: String },
    RenameProfile { id: String, name: String },
    DeleteProfile { id: String, name: String },
    FontPicker { query: String, scroll: f32 },
    Message { title: String, body: String },
}

pub struct Ui {
    pub gfx: Option<Gfx>,
    pub dpi_scale: f32,
    pub state: UiState,
    pub hwnd: HWND,
}

pub struct UiState {
    pub app: App,
    pub page: Page,
    pub page_w: f32,
    pub selected_monitor: String,
    pub preview_monitor: String,
    pub bg_tabs: HashMap<String, BgTab>,
    pub scroll: f32,
    pub max_scroll: f32,
    pub hits: Vec<Hit>,
    pub hit_clip: Rect,
    pub mouse: (f32, f32),
    pub pressed: Option<Act>,
    pub drag: Option<DragState>,
    pub modal: Option<Modal>,
    pub toast: Option<(String, Instant)>,
    pub images: ImageCache,
    pub monitor_rects: Vec<(String, Rect)>,
    pub monitor_scales: HashMap<String, f32>,
    pub stage_rect: Rect,
    pub angle_track: Rect,
    pub size_track: Rect,
    pub opacity_track: Rect,
    pub clock_preview_rect: Rect,
    pub font_list_rect: Rect,
    pub font_row_h: f32,
    pub hot: bool,
    pub cursor: u8, // 0 arrow, 1 hand, 2 size-we, 3 size-all
    pub clock_drag_dirty: bool,
    pub bg_bmp: Option<ID2D1Bitmap>,
    pub stage_bmp: Option<ID2D1Bitmap>,
    pub controls_rect: Rect,
    pub controls_scroll: f32,
    pub controls_content_h: f32,
    pub last_clock_key: (u32, u32),
    /// Currently focused interactive control for Tab/Shift+Tab, Enter/Space
    /// activation, the visible focus ring and the MSAA accessibility tree.
    pub focus: Option<FocusKey>,
    /// Logical client position of an image file being dragged over the window
    /// (from the OLE IDropTarget), used to highlight the target display.
    pub drag_hover: Option<(f32, f32)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BtnStyle {
    Normal,
    Primary,
    Ghost,
    Danger,
}

pub const SOLID_PRESETS: [(&str, &str); 8] = [
    ("Ink", "#0B1020"),
    ("Slate", "#1E293B"),
    ("Forest", "#14342B"),
    ("Wine", "#3B1F2B"),
    ("Teal", "#0F3D3E"),
    ("Sky", "#5B8FB9"),
    ("Sand", "#D8C3A5"),
    ("Paper", "#F1EFE9"),
];

pub const GRADIENT_PRESETS: [(&str, &str, &str, f32); 8] = [
    ("Midnight", "#0B1026", "#1E3A6E", 150.0),
    ("Ocean", "#0F2027", "#2C5364", 135.0),
    ("Aurora", "#0B3D4F", "#1F8A70", 120.0),
    ("Dusk", "#42275A", "#B06AB3", 140.0),
    ("Ember", "#3A1C1C", "#C05D3A", 135.0),
    ("Sunset", "#FF7E5F", "#FEB47B", 135.0),
    ("Blossom", "#FBC2EB", "#A6C1EE", 140.0),
    ("Sage", "#DCE8D5", "#8FB996", 155.0),
];
pub const DEFAULT_GRADIENT: (&str, &str, &str, f32) = GRADIENT_PRESETS[1];

pub const TEMPLATES: [(&str, &str, &str); 8] = [
    ("flip", "Wallpaper Engine", "Flat digits and AM/PM below, the Wallpaper Engine flip clock look. Picking it applies Arial Bold 600 px, grey on black."),
    ("classic", "Classic", "Free-standing time with the date underneath."),
    ("card", "Glass card", "Time on a frosted glass card."),
    ("tiles", "Tiles", "Hours and minutes on separate dark tiles with a colon."),
    ("split", "Split", "Time on the left, weekday and date on the right."),
    ("poster", "Day focus", "Weekday above, time in the middle, date below."),
    ("bar", "Compact bar", "One slim glass bar with time and date."),
    ("outline", "Outline", "Time inside a thin rounded frame."),
];

pub const COLOR_PRESETS: [(&str, &str); 5] = [
    ("Frost", "#F2F5FB"),
    ("Warm", "#FFD9A0"),
    ("Mint", "#A9F2E4"),
    ("Rose", "#FFB4C8"),
    ("Lilac", "#C7BFFF"),
];
pub const WEIGHTS: [(u32, &str); 4] = [(300, "Light"), (400, "Regular"), (500, "Medium"), (700, "Bold")];

pub fn intersect(a: Rect, b: Rect) -> Rect {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let r = (a.x + a.w).min(b.x + b.w);
    let btm = (a.y + a.h).min(b.y + b.h);
    Rect::new(x, y, (r - x).max(0.0), (btm - y).max(0.0))
}

pub fn base_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

fn drop_fake_shadow(gfx: &Gfx, r: Rect, radius: f32, spread: f32, down: f32, alpha: f32) {
    for (i, k) in [1.0f32, 0.7, 0.4].iter().enumerate() {
        let grow = spread * (i as f32 + 1.0) / 3.0;
        let rr = Rect::new(r.x - grow, r.y - grow + down, r.w + grow * 2.0, r.h + grow * 2.0);
        gfx.fill_round(rr, radius + grow, Col::black(alpha * k * 0.33));
    }
}

impl UiState {
    fn monitor_label(&self, id: &str) -> String {
        self.app.monitors.iter().find(|m| m.id == id).map(|m| m.label.clone()).unwrap_or_default()
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn hit(&mut self, rect: Rect, act: Act) {
        self.hit_rect(rect, act, None);
    }

    pub fn hit_rect(&mut self, rect: Rect, act: Act, drag: Option<DragKind>) {
        let r = intersect(rect, self.hit_clip);
        if r.w > 0.5 && r.h > 0.5 {
            self.hits.push(Hit { rect: r, act, drag });
        }
    }

    pub fn hover(&self, r: Rect) -> bool {
        r.contains(self.mouse.0, self.mouse.1) && self.hit_clip.contains(self.mouse.0, self.mouse.1)
    }

    // ---------------- Shared widgets ----------------

    pub fn panel(&self, g: &Gfx, r: Rect, radius: f32) {
        drop_fake_shadow(g, r, radius, 10.0, 6.0, 0.16);
        g.fill_round_vgrad(r, radius, Col::white(0.085), Col::white(0.04));
        g.stroke_round(r.inset(0.5, 0.5), radius, LINE, 1.0);
        // inset top highlight
        g.fill_round(Rect::new(r.x + radius, r.y + 1.0, (r.w - radius * 2.0).max(0.0), 1.0), 0.5, Col::white(0.07));
    }

    pub fn pill(&mut self, g: &mut Gfx, right: f32, cy: f32, text: &str, dot: Col) {
        let tw = g.text_width(text, 11.5, 550, UI_FONT);
        let w = 12.0 + 6.0 + 7.0 + tw + 12.0;
        let r = Rect::new(right - w, cy - 15.0, w, 30.0);
        g.fill_round(r, 15.0, Col::white(0.055));
        g.stroke_round(r.inset(0.5, 0.5), 15.0, Col::white(0.085), 1.0);
        if dot.a > 0.0 {
            g.fill_circle(r.x + 12.0 + 3.0, cy, 6.0, dot.with_a(0.13));
            g.fill_circle(r.x + 12.0 + 3.0, cy, 3.0, dot);
        }
        g.text(r.x + 12.0 + 6.0 + 7.0, cy, text, 11.5, 550, TEXT2, UI_FONT);
    }

    pub fn button(&mut self, g: &mut Gfx, r: Rect, label: &str, style: BtnStyle, enabled: bool, act: Act) -> bool {
        let hover = enabled && self.hover(r);
        let small = r.h <= 30.5;
        let radius = if small { 8.0 } else { 10.0 };
        let alpha = if enabled { 1.0 } else { 0.38 };
        match style {
            BtnStyle::Primary => {
                let (top, bot) = if hover { (Col::hex(0x97cdff), Col::hex(0x7eabff)) } else { (Col::hex(0x8ac4ff), Col::hex(0x719ffb)) };
                if enabled {
                    g.fill_round(Rect::new(r.x - 1.0, r.y + 3.0, r.w + 2.0, r.h + 2.0), radius + 2.0, Col::new(96.0 / 255.0, 148.0 / 255.0, 1.0, if hover { 0.22 } else { 0.16 }));
                }
                g.fill_round_vgrad(r, radius, top.fade(alpha), bot.fade(alpha));
                g.stroke_round(r.inset(0.5, 0.5), radius, Col::white(if hover { 0.38 } else { 0.26 }).fade(alpha), 1.0);
                let tc = Col::hex(0x07101f).fade(alpha);
                if small {
                    let tw = g.text_width(label, 11.5, 650, UI_FONT);
                    if label == "Choose image" {
                        draw_icon(g, Icon::Image, Rect::new(r.x + 10.0, r.y + r.h * 0.5 - 7.0, 14.0, 14.0), tc, 1.6);
                        g.text(r.x + 10.0 + 14.0 + 7.0, r.y + r.h * 0.5, label, 11.5, 650, tc, UI_FONT);
                    } else {
                        g.text_c(r.x + r.w * 0.5, r.y + r.h * 0.5, label, 11.5, 650, tc, UI_FONT);
                    }
                    let _ = tw;
                } else {
                    g.text_c(r.x + r.w * 0.5, r.y + r.h * 0.5, label, 12.5, 650, tc, UI_FONT);
                }
            }
            BtnStyle::Ghost => {
                if hover {
                    g.fill_round(r, radius, Col::white(0.06));
                }
                let tc = if hover { TEXT } else { TEXT2 };
                self.button_label(g, r, label, 11.5, 550, tc.fade(alpha), small, false);
            }
            BtnStyle::Danger => {
                if hover {
                    g.fill_round(r, radius, Col::new(1.0, 122.0 / 255.0, 122.0 / 255.0, 0.14));
                    g.stroke_round(r.inset(0.5, 0.5), radius, Col::new(1.0, 122.0 / 255.0, 122.0 / 255.0, 0.35), 1.0);
                } else {
                    g.fill_round(r, radius, Col::white(0.07));
                    g.stroke_round(r.inset(0.5, 0.5), radius, LINE_STRONG, 1.0);
                }
                let tc = if hover { Col::hex(0xffb3b3) } else { TEXT };
                self.button_label(g, r, label, if small { 11.5 } else { 12.5 }, 550, tc, small, false);
            }
            BtnStyle::Normal => {
                g.fill_round(r, radius, Col::white(if hover { 0.11 } else { 0.07 }));
                g.stroke_round(r.inset(0.5, 0.5), radius, if hover { Col::white(0.23) } else { LINE_STRONG }, 1.0);
                self.button_label(g, r, label, if small { 11.5 } else { 12.5 }, 550, TEXT, small, false);
            }
        }
        if enabled {
            self.hit(r, act);
        }
        hover
    }

    fn button_label(&mut self, g: &mut Gfx, r: Rect, label: &str, size: f32, weight: u32, color: Col, small: bool, _primary: bool) {
        let cy = r.y + r.h * 0.5;
        match label {
            "Choose image" => {
                let tw = g.text_width(label, size, weight, UI_FONT);
                let total = 14.0 + 7.0 + tw;
                let x = r.x + (r.w - total) * 0.5;
                draw_icon(g, Icon::Image, Rect::new(x, cy - 7.0, 14.0, 14.0), color, 1.6);
                g.text(x + 14.0 + 7.0, cy, label, size, weight, color, UI_FONT);
            }
            "Save current setup" | "Save another look" | "+ Save current setup" => {
                let text = label.trim_start_matches("+ ");
                let tw = g.text_width(text, size, weight, UI_FONT);
                let total = 14.0 + 7.0 + tw;
                let x = r.x + (r.w - total) * 0.5;
                draw_icon(g, Icon::Plus, Rect::new(x, cy - 7.0, 14.0, 14.0), color, 1.8);
                g.text(x + 14.0 + 7.0, cy, text, size, weight, color, UI_FONT);
            }
            "Open clock settings" => {
                let tw = g.text_width(label, size, weight, UI_FONT);
                let total = 14.0 + 7.0 + tw;
                let x = r.x + (r.w - total) * 0.5;
                draw_icon(g, Icon::Clock, Rect::new(x, cy - 7.0, 14.0, 14.0), color, 1.6);
                g.text(x + 14.0 + 7.0, cy, label, size, weight, color, UI_FONT);
            }
            _ => {
                let _ = small;
                g.text_c(r.x + r.w * 0.5, cy, label, size, weight, color, UI_FONT);
            }
        }
    }

    pub fn switch(&mut self, g: &Gfx, r: Rect, on: bool, act: Act) {
        let hover = self.hover(r);
        if on {
            g.fill_round_vgrad(r, r.h * 0.5, Col::hex(0x8ac4ff), Col::hex(0x6c9cf8));
            g.stroke_round(r.inset(0.5, 0.5), r.h * 0.5, Col::white(if hover { 0.4 } else { 0.28 }), 1.0);
            g.fill_circle(r.x + 2.0 + 16.0 + 8.0, r.y + 2.0 + 8.0, 8.0, Col::white(1.0));
        } else {
            g.fill_round(r, r.h * 0.5, Col::white(if hover { 0.14 } else { 0.10 }));
            g.stroke_round(r.inset(0.5, 0.5), r.h * 0.5, Col::white(0.10), 1.0);
            g.fill_circle(r.x + 2.0 + 8.0, r.y + 2.0 + 8.0, 8.0, Col::white(1.0));
        }
        self.hit(r, act);
    }

    /// Segmented control. Returns clicked index if any.
    pub fn segmented(&mut self, g: &mut Gfx, x: f32, y: f32, labels: &[&str], active: usize, pad_x: f32, make_act: impl Fn(usize) -> Act) -> f32 {
        let mut widths = Vec::new();
        let mut total = 3.0 * 2.0 + 2.0; // container padding + border
        for l in labels {
            let w = g.text_width(l, 12.0, 550, UI_FONT) + pad_x * 2.0;
            widths.push(w);
            total += w;
        }
        total += 2.0 * (labels.len().saturating_sub(1)) as f32;
        let r = Rect::new(x, y, total, 36.0);
        g.fill_round(r, 11.0, Col::new(0.0, 0.0, 0.0, 0.24));
        g.stroke_round(r.inset(0.5, 0.5), 10.5, Col::white(0.07), 1.0);
        let mut bx = r.x + 1.0 + 3.0;
        for (i, l) in labels.iter().enumerate() {
            let br = Rect::new(bx, r.y + 1.0 + 3.0, widths[i], 28.0);
            let hov = self.hover(br);
            if i == active {
                g.fill_round_vgrad(br, 8.0, Col::white(0.17), Col::white(0.09));
                g.stroke_round(br.inset(0.5, 0.5), 7.5, Col::white(0.10), 1.0);
                g.text_c(br.x + br.w * 0.5, br.y + 14.0, l, 12.0, 550, Col::white(1.0), UI_FONT);
            } else {
                if hov {
                    g.fill_round(br, 8.0, Col::white(0.04));
                }
                g.text_c(br.x + br.w * 0.5, br.y + 14.0, l, 12.0, 550, if hov { TEXT } else { TEXT2 }, UI_FONT);
            }
            self.hit(br, make_act(i));
            bx += widths[i] + 2.0;
        }
        total
    }

    pub fn section_label(&self, g: &mut Gfx, x: f32, y: f32, text: &str) {
        g.text(x, y + 8.0, text, 11.0, 600, MUTED, UI_FONT);
    }

    pub fn slider(&mut self, g: &Gfx, track: Rect, value: f32, min: f32, max: f32) {
        g.fill_round(track, 3.0, Col::white(0.08));
        let t = ((value - min) / (max - min)).clamp(0.0, 1.0);
        g.fill_round(Rect::new(track.x, track.y, track.w * t, track.h), 3.0, Col::hex(0x7cb9ff));
        g.fill_circle(track.x + track.w * t, track.y + track.h * 0.5, 8.0, Col::white(1.0));
        g.stroke_circle(track.x + track.w * t, track.y + track.h * 0.5, 8.0, Col::new(0.0, 0.0, 0.0, 0.25), 1.0);
    }

    pub fn wrap_lines(&mut self, g: &mut Gfx, text: &str, size: f32, weight: u32, max_w: f32) -> Vec<String> {
        let mut out = Vec::new();
        let localized = if self.app.ui_is_thai() {
            crate::i18n::translate(text).into_owned()
        } else {
            text.to_string()
        };
        for para in localized.split('\n') {
            let mut line = String::new();
            for word in para.split_whitespace() {
                let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if g.text_width(&candidate, size, weight, UI_FONT) <= max_w || line.is_empty() {
                    line = candidate;
                } else {
                    out.push(std::mem::take(&mut line));
                    line = word.to_string();
                }
            }
            if !line.is_empty() {
                out.push(line);
            }
        }
        out
    }
}

impl UiState {
    pub fn new(app: App) -> Self {
        let selected = app.monitors.iter().find(|m| m.is_primary).or_else(|| app.monitors.first()).map(|m| m.id.clone()).unwrap_or_default();
        let preview = app
            .monitors
            .iter()
            .find(|m| app.settings.displays.get(&m.id).map(|d| d.clock_enabled).unwrap_or(false))
            .or_else(|| app.monitors.iter().find(|m| m.is_primary))
            .or_else(|| app.monitors.first())
            .map(|m| m.id.clone())
            .unwrap_or_default();
        Self {
            app,
            page: Page::Displays,
            page_w: CONTENT_W,
            selected_monitor: selected,
            preview_monitor: preview,
            bg_tabs: HashMap::new(),
            scroll: 0.0,
            max_scroll: 0.0,
            hits: Vec::new(),
            hit_clip: Rect::new(0.0, 0.0, 1210.0, 800.0),
            mouse: (-100.0, -100.0),
            pressed: None,
            drag: None,
            modal: None,
            toast: None,
            images: ImageCache::new(),
            monitor_rects: Vec::new(),
            monitor_scales: HashMap::new(),
            stage_rect: Rect::default(),
            angle_track: Rect::default(),
            size_track: Rect::default(),
            opacity_track: Rect::default(),
            clock_preview_rect: Rect::default(),
            font_list_rect: Rect::default(),
            font_row_h: 38.0,
            hot: false,
            cursor: 0,
            clock_drag_dirty: false,
            bg_bmp: None,
            stage_bmp: None,
            controls_rect: Rect::default(),
            controls_scroll: 0.0,
            controls_content_h: 0.0,
            last_clock_key: (u32::MAX, u32::MAX),
            focus: None,
            drag_hover: None,
        }
    }

    fn selected(&self) -> Option<crate::monitors::MonitorInfo> {
        self.app.monitors.iter().find(|m| m.id == self.selected_monitor).cloned().or_else(|| self.app.monitors.first().cloned())
    }

    /// Width of the scrolling page content. The original WebView2 UI uses a
    /// custom 8 px vertical scrollbar that takes layout width whenever a page
    /// overflows, so Displays and Clock are 8 px narrower at the default size
    /// while Profiles and General use the full width.
    fn page_content_width(&self, page: Page, h_log: f32) -> f32 {
        let scrollbar = match page {
            Page::Displays => {
                // Arrangement panel + background panel (height depends on the
                // active tab) + the two bottom cards + bottom padding.
                if self.app.monitors.is_empty() {
                    false
                } else {
                    let tab = self.selected().map(|m| {
                        if let Some(t) = self.bg_tabs.get(&m.id) {
                            *t
                        } else if let Some(b) = self.app.display(&m.id).backdrop {
                            if b.kind == "solid" { BgTab::Solid } else { BgTab::Gradient }
                        } else {
                            BgTab::Image
                        }
                    }).unwrap_or(BgTab::Image);
                    let body_h = match tab {
                        BgTab::Image => 58.0,
                        BgTab::Solid => 34.0,
                        BgTab::Gradient => 58.0 + 14.0 + 58.0,
                    };
                    let content_h = 487.3 + (90.0 + body_h) + 16.0 + 154.0 + 26.0;
                    h_log < content_h
                }
            }
            // The clock page's sticky controls panel is sized to the viewport
            // and the page still has 24px of bottom overflow, so like the
            // original it keeps its scrollbar at normal window sizes.
            Page::Clock => true,
            Page::Profiles => {
                let cells = self.app.settings.profiles.len() + 1;
                let rows = (cells + 1) / 2;
                let bottom = 119.3 + rows as f32 * 270.0 + rows.saturating_sub(1) as f32 * 16.0 + 26.0;
                h_log < bottom
            }
            Page::General => h_log < 772.0,
        };
        CONTENT_W - if scrollbar { PAGE_SCROLLBAR_W } else { 0.0 }
    }

    fn bg_tab_for(&mut self, id: &str) -> BgTab {
        if let Some(t) = self.bg_tabs.get(id) {
            return *t;
        }
        let d = self.app.display(id);
        if let Some(b) = d.backdrop {
            if b.kind == "solid" {
                return BgTab::Solid;
            }
            return BgTab::Gradient;
        }
        BgTab::Image
    }

    pub fn clock_template_id(&self) -> &'static str {
        let t = self.app.settings.clock.template_id();
        TEMPLATES.iter().find(|x| x.0 == t).map(|x| x.0).unwrap_or("classic")
    }

    pub fn clock_summary(&self, clock_on: bool) -> String {
        let c = &self.app.settings.clock;
        if !clock_on {
            return "Clock is off for this display. Turn it on, then fine-tune the layout, type, colour and placement.".into();
        }
        format!(
            "{}{}, {}, {} {} px",
            if c.use_24h { "24-hour" } else { "12-hour" },
            if c.show_seconds { " with seconds" } else { "" },
            TEMPLATES.iter().find(|x| x.0 == c.template_id()).map(|x| x.1).unwrap_or("Classic"),
            c.font_family,
            c.font_size.round() as i32
        )
    }
}

// ======================= Ui (outer, owns Gfx) =======================

impl Ui {
    pub fn new(app: App) -> Self {
        Self {
            gfx: None,
            dpi_scale: 1.0,
            state: UiState::new(app),
            hwnd: HWND(std::ptr::null_mut()),
        }
    }

    pub fn dpi_scale(&self) -> f32 {
        self.dpi_scale
    }

    pub fn startup_apply(&mut self) -> Vec<String> {
        let problems = self.state.app.apply_all();
        if self.state.selected_monitor.is_empty() {
            if let Some(m) = self.state.app.monitors.first() {
                self.state.selected_monitor = m.id.clone();
                self.state.preview_monitor = m.id.clone();
            }
        }
        problems
    }

    pub fn shutdown(&mut self) {
        self.state.app.overlays.stop_all();
        self.gfx = None;
        self.state.bg_bmp = None;
        self.state.stage_bmp = None;
    }

    pub fn on_hide(&mut self) {
        // Free the settings-window surfaces while the app lives in the tray.
        unsafe {
            let _ = ReleaseCapture();
        }
        self.gfx = None;
        self.state.bg_bmp = None;
        self.state.stage_bmp = None;
        self.state.images.clear();
        self.state.drag = None;
        self.state.modal = None;
        self.state.focus = None;
        self.state.drag_hover = None;
    }

    pub fn on_show(&mut self) {
        self.state.app.monitors = crate::monitors::list_monitors();
        self.state.focus = None;
        self.state.drag_hover = None;
        if !self.state.app.monitors.iter().any(|m| m.id == self.state.selected_monitor) {
            self.state.selected_monitor = self.state.app.monitors.iter().find(|m| m.is_primary).or_else(|| self.state.app.monitors.first()).map(|m| m.id.clone()).unwrap_or_default();
        }
        if !self.state.app.monitors.iter().any(|m| m.id == self.state.preview_monitor) {
            self.state.preview_monitor = self.state.selected_monitor.clone();
        }
        self.state.scroll = 0.0;
        self.state.controls_scroll = 0.0;
        self.state.controls_content_h = 0.0;
        self.state.last_clock_key = (u32::MAX, u32::MAX);
    }

    /// Timer tick: repaint only when the visible clock minute/second changes or
    /// a toast needs to disappear. Keeps an idle open window essentially at 0% CPU.
    pub fn on_timer(&mut self, hwnd: HWND) {
        let now = Local::now();
        let key = (now.hour() * 60 + now.minute(), now.second());
        let show_sec = self.state.app.settings.clock.show_seconds;
        let changed = if show_sec { self.state.last_clock_key != key } else { self.state.last_clock_key.0 != key.0 };
        let toast_expired = self.state.toast.as_ref().map(|(_, at)| at.elapsed() >= Duration::from_secs(4)).unwrap_or(false);
        if changed {
            self.state.last_clock_key = key;
            Self::invalidate(hwnd);
        } else if toast_expired {
            self.state.toast = None;
            Self::invalidate(hwnd);
        }
    }

    /// React to a real display hot-plug, unplug, resolution or DPI change.
    /// Applies the stored per-monitor wallpapers and rebuilds clock overlays for the new layout.
    pub fn on_display_change(&mut self, hwnd: HWND) {
        let fresh = crate::monitors::list_monitors();
        if crate::monitors::layout_signature(&fresh) == crate::monitors::layout_signature(&self.state.app.monitors) {
            return;
        }
        self.state.app.monitors = fresh;
        let problems = self.state.app.apply_wallpapers();
        self.state.app.sync_overlays();
        if !self.state.app.monitors.iter().any(|m| m.id == self.state.selected_monitor) {
            self.state.selected_monitor = self
                .state
                .app
                .monitors
                .iter()
                .find(|m| m.is_primary)
                .or_else(|| self.state.app.monitors.first())
                .map(|m| m.id.clone())
                .unwrap_or_default();
        }
        if !self.state.app.monitors.iter().any(|m| m.id == self.state.preview_monitor) {
            self.state.preview_monitor = self.state.selected_monitor.clone();
        }
        self.state.images.clear();
        self.state.bg_bmp = None;
        self.state.stage_bmp = None;
        if problems.is_empty() {
            self.state.toast("Display layout updated.");
        } else {
            self.state.toast(format!("Display layout updated with {} warning(s).", problems.len()));
        }
        Self::invalidate(hwnd);
    }

    pub fn refresh_dpi(&mut self, hwnd: HWND) {
        self.dpi_scale = crate::ui_scale_for_window(hwnd);
        self.state.bg_bmp = None;
        self.state.stage_bmp = None;
        self.state.images.clear();
        unsafe {
            let mut rc = windows::Win32::Foundation::RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let (w, h) = ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1));
            if let Some(g) = self.gfx.as_mut() {
                g.resize(w, h, self.dpi_scale);
            }
        }
    }

    pub fn on_resize(&mut self, w_px: i32, h_px: i32) {
        self.state.bg_bmp = None;
        self.state.stage_bmp = None;
        if let Some(g) = self.gfx.as_mut() {
            g.resize(w_px, h_px, self.dpi_scale);
        }
    }

    fn ensure_gfx(&mut self, hwnd: HWND) -> bool {
        if self.gfx.is_none() {
            unsafe {
                self.dpi_scale = crate::ui_scale_for_window(hwnd);
                let mut rc = windows::Win32::Foundation::RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(1);
                let h = (rc.bottom - rc.top).max(1);
                match Gfx::new(w, h, self.dpi_scale) {
                    Ok(g) => self.gfx = Some(g),
                    Err(err) => {
                        eprintln!("Glasspaper Native: graphics init failed: {err}");
                        return false;
                    }
                }
            }
        }
        true
    }

    pub fn render(&mut self, hwnd: HWND) {
        if !self.ensure_gfx(hwnd) {
            return;
        }
        unsafe {
            let mut rc = windows::Win32::Foundation::RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let (w, h) = ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1));
            if let Some(g) = self.gfx.as_mut() {
                if g.w_px != w || g.h_px != h {
                    g.resize(w, h, self.dpi_scale);
                    self.state.bg_bmp = None;
                    self.state.stage_bmp = None;
                }
            }
        }
        let dpi = self.dpi_scale;
        let thai = self.state.app.ui_is_thai();
        let g = self.gfx.as_mut().unwrap();
        g.set_thai(thai);
        let w_log = g.w_px as f32 / dpi;
        let h_log = g.h_px as f32 / dpi;
        let s = &mut self.state;
        if s.bg_bmp.is_none() {
            s.bg_bmp = Some(make_background(g, g.w_px, g.h_px));
        }
        if s.stage_bmp.is_none() {
            s.stage_bmp = Some(make_stage_bg(g, (892.0 * dpi).round() as i32, (264.0 * dpi).round() as i32));
        }
        g.begin(BG_BASE);
        if let Some(b) = &s.bg_bmp {
            draw_bitmap(g, b, Rect::new(0.0, 0.0, w_log, h_log), 1.0);
        }
        s.hits.clear();
        s.hot = false;
        s.cursor = 0;
        s.monitor_rects.clear();
        s.monitor_scales.clear();
        s.max_scroll = 0.0;
        // controls_content_h is measured at the end of draw_clock_page and
        // intentionally not reset here: draw_clock_page clamps controls_scroll
        // against the previous measurement, then refreshes it for the next frame.

        // Sidebar backdrop strip + hairline border.
        g.fill_round_vgrad(Rect::new(0.0, 0.0, SIDEBAR_W, h_log), 0.0, Col::white(0.075), Col::white(0.026));
        g.fill_rect(Rect::new(SIDEBAR_W - 1.0, 0.0, 1.0, h_log), Col::white(0.09));

        // Main page content.
        let page = s.page;
        s.page_w = s.page_content_width(page, h_log);
        s.hit_clip = Rect::new(SIDEBAR_W, 0.0, (w_log - SIDEBAR_W).max(0.0), h_log);
        g.push_clip(s.hit_clip);
        let content_h = draw_page(g, s, page, w_log, h_log);
        g.pop_clip();
        s.max_scroll = (content_h - h_log).max(0.0);
        if s.scroll > s.max_scroll {
            s.scroll = s.max_scroll;
        }

        // Outer page scrollbar (the original's custom 8px track with a 4px
        // rounded thumb inset by 2px). Only shown when the page overflows.
        if s.max_scroll > 0.5 && content_h > h_log + 0.5 {
            let track_h = (h_log - 4.0).max(1.0);
            let thumb_h = (track_h * (h_log / content_h)).clamp(36.0, track_h);
            let travel = (track_h - thumb_h).max(0.0);
            let frac = if s.max_scroll > 0.0 { (s.scroll / s.max_scroll).clamp(0.0, 1.0) } else { 0.0 };
            let ty = 2.0 + frac * travel;
            g.fill_round(Rect::new(w_log - 6.0, ty, 4.0, thumb_h), 2.0, Col::white(0.13));
        }
        // Inner scrollbar for the sticky clock controls panel.
        if page == Page::Clock && s.modal.is_none() {
            let visible_h = s.controls_rect.h;
            let cmax = (s.controls_content_h - visible_h).max(0.0);
            if cmax > 0.5 && visible_h > 1.0 {
                let track_h = (visible_h - 4.0).max(1.0);
                let thumb_h = (track_h * (visible_h / s.controls_content_h.max(1.0))).clamp(36.0, track_h);
                let travel = (track_h - thumb_h).max(0.0);
                let frac = (s.controls_scroll / cmax).clamp(0.0, 1.0);
                let ty = s.controls_rect.y + 2.0 + frac * travel;
                g.fill_round(Rect::new(s.controls_rect.right() - 7.0, ty, 4.0, thumb_h), 2.0, Col::white(0.13));
            }
        }

        // Sidebar navigation and footer.
        s.hit_clip = Rect::new(0.0, 0.0, SIDEBAR_W, h_log);
        draw_sidebar(g, s, w_log, h_log);

        // Live drop target highlight while an image is dragged from Explorer.
        if s.modal.is_none() {
            if let Some((mx, my)) = s.drag_hover {
                let tile_target = if page == Page::Displays {
                    s.monitor_rects.iter().find(|(_, r)| r.contains(mx, my)).cloned()
                } else {
                    None
                };
                let target_id = tile_target.as_ref().map(|(id, _)| id.clone()).unwrap_or_else(|| s.selected_monitor.clone());
                let target_label = s.app.monitors.iter().find(|m| m.id == target_id).map(|m| m.label.clone()).unwrap_or_else(|| "display".into());
                if let Some((_, rect)) = tile_target.as_ref() {
                    g.fill_round(rect.inset(-4.0, -4.0), 15.0, Col::new(0.55, 0.80, 1.0, 0.16));
                    g.stroke_round(rect.inset(-3.0, -3.0), 14.0, Col::new(0.55, 0.80, 1.0, 0.95), 2.6);
                    g.stroke_round(rect.inset(-6.0, -6.0), 16.0, Col::white(0.25), 1.0);
                }
                let hint = format!("Drop image to set wallpaper for {target_label}");
                let tw = g.text_width(&hint, 12.5, 600, UI_FONT) + 36.0;
                let hr = Rect::new((w_log - tw) * 0.5, h_log - 92.0, tw, 38.0);
                g.fill_round(hr, 19.0, Col::new(0.07, 0.13, 0.26, 0.96));
                g.stroke_round(hr.inset(0.5, 0.5), 18.5, Col::new(0.55, 0.80, 1.0, 0.7), 1.2);
                g.text_c(hr.x + hr.w * 0.5, hr.y + 19.0, &hint, 12.5, 600, Col::white(0.98), UI_FONT);
            }
        }

        // Modal overlay sits above everything else. Clear underlying page and
        // sidebar hits so clicks, Tab focus and the screen-reader tree use only
        // the dialog's own controls while a modal is open.
        if s.modal.is_some() {
            g.fill_rect(Rect::new(0.0, 0.0, w_log, h_log), Col::black(0.55));
            s.hits.clear();
            s.hit_clip = Rect::new(0.0, 0.0, w_log, h_log);
            draw_modal(g, s, w_log, h_log);
        }

        // Keyboard focus ring: a bright inner line and a soft outer halo so it
        // stays visible on both light presets and the dark settings surfaces.
        if let Some(key) = s.focus.as_ref() {
            if let Some(idx) = hit_index_for_key(&s.hits, key) {
                let rect = s.hits[idx].rect;
                let rr = rect.inset(-2.0, -2.0);
                let radius = (rr.h * 0.5).min(12.0).max(4.0);
                g.stroke_round(rr, radius, Col::new(0.55, 0.78, 1.0, 0.55), 4.0);
                g.stroke_round(rr, radius, Col::white(0.98), 1.8);
            }
        }

        // Toast.
        if let Some((msg, at)) = s.toast.clone() {
            if at.elapsed() < Duration::from_secs(4) {
                let tw = g.text_width(&msg, 12.0, 550, UI_FONT).min(560.0) + 28.0;
                let tr = Rect::new((w_log - tw) * 0.5, h_log - 54.0, tw, 36.0);
                g.fill_round(tr, 12.0, Col::new(0.06, 0.09, 0.16, 0.96));
                g.stroke_round(tr.inset(0.5, 0.5), 11.5, Col::white(0.14), 1.0);
                g.text_c(tr.x + tr.w * 0.5, tr.y + 18.0, &msg, 12.0, 550, TEXT, UI_FONT);
            } else {
                s.toast = None;
            }
        }

        // Cursor shape for the next WM_SETCURSOR.
        s.hot = s.hits.iter().any(|h| h.rect.contains(s.mouse.0, s.mouse.1));
        s.cursor = if let Some(drag) = &s.drag {
            match drag {
                DragState::ClockMove { .. } | DragState::MonitorMove { .. } => 3,
                DragState::FontScroll { .. } => 0,
                _ => 2,
            }
        } else if let Some(h) = s.hits.iter().rev().find(|h| h.rect.contains(s.mouse.0, s.mouse.1)) {
            match h.drag {
                Some(DragKind::ClockMove) | Some(DragKind::MonitorMove) => 3,
                Some(_) => 2,
                None => 1,
            }
        } else {
            0
        };
        g.end();
        g.present(hwnd);
    }

    pub fn apply_cursor(&mut self) -> bool {
        let id = match self.state.cursor {
            1 => IDC_HAND,
            2 => IDC_SIZEWE,
            3 => IDC_SIZEALL,
            _ => IDC_ARROW,
        };
        unsafe {
            if let Ok(c) = LoadCursorW(None, id) {
                SetCursor(Some(c));
            }
        }
        true
    }

    pub fn in_drag_region(&self, x_px: f32, y_px: f32) -> bool {
        let dpi = self.dpi_scale;
        let x = x_px / dpi;
        let y = y_px / dpi;
        if self.state.modal.is_some() {
            return false;
        }
        // Sidebar titlebar strip (leave room for traffic lights and nav).
        if y < 46.0 && x < SIDEBAR_W - 4.0 {
            return true;
        }
        // Main top strip.
        if y < 26.0 && x >= SIDEBAR_W {
            return true;
        }
        false
    }

    fn logical(&self, x_px: f32, y_px: f32) -> (f32, f32) {
        (x_px / self.dpi_scale, y_px / self.dpi_scale)
    }

    fn invalidate(hwnd: HWND) {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }

    pub fn on_mouse_move(&mut self, hwnd: HWND, x_px: f32, y_px: f32) {
        let (x, y) = self.logical(x_px, y_px);
        self.state.mouse = (x, y);
        if self.state.drag.is_some() {
            self.apply_drag(hwnd, x, y);
        }
        Self::invalidate(hwnd);
    }

    pub fn on_lbutton_down(&mut self, hwnd: HWND, x_px: f32, y_px: f32) {
        let (x, y) = self.logical(x_px, y_px);
        self.state.mouse = (x, y);
        // Native window drag in title regions.
        if self.state.modal.is_none() && self.in_drag_region(x_px, y_px) {
            let on_btn = self.state.hits.iter().rev().any(|h| h.rect.contains(x, y));
            if !on_btn {
                unsafe {
                    let _ = ReleaseCapture();
                    let _ = SendMessageW(hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0)));
                }
                return;
            }
        }
        let hit = self.state.hits.iter().enumerate().rev().find(|(_, h)| h.rect.contains(x, y)).map(|(i, h)| (i, h.clone()));
        if let Some((hit_index, h)) = hit {
            self.state.focus = key_for_hit_index(&self.state.hits, hit_index);
            crate::access::notify_focus_state(hwnd, &self.state);
            self.state.pressed = Some(h.act.clone());
            if let Some(kind) = h.drag {
                let clock = self.state.app.settings.clock.clone();
                let drag = match kind {
                    DragKind::BgAngle => DragState::BgAngle { monitor: self.state.selected_monitor.clone() },
                    DragKind::ClockMove => DragState::ClockMove { monitor: self.state.preview_monitor.clone() },
                    DragKind::FontSize => DragState::FontSize { start_x: x, start_val: clock.font_size },
                    DragKind::Opacity => DragState::Opacity { start_x: x, start_val: clock.opacity },
                    DragKind::FontScroll => {
                        let scroll = match &self.state.modal {
                            Some(Modal::FontPicker { scroll, .. }) => *scroll,
                            _ => 0.0,
                        };
                        DragState::FontScroll { start_y: y, start_scroll: scroll }
                    }
                    DragKind::MonitorMove => {
                        let id = match &h.act {
                            Act::SelectMonitor(id) => id.clone(),
                            _ => self.state.selected_monitor.clone(),
                        };
                        let fallback = self.state.app.monitors.iter().find(|m| m.id == id);
                        let (vx, vy) = match self.state.app.settings.layout.get(&id) {
                            Some(p) => (p[0], p[1]),
                            None => (fallback.map(|m| m.left as f32).unwrap_or(0.0), fallback.map(|m| m.top as f32).unwrap_or(0.0)),
                        };
                        let scale = self.state.monitor_scales.get(&id).copied().unwrap_or(1.0).max(0.0001);
                        DragState::MonitorMove {
                            id,
                            start_x: x,
                            start_y: y,
                            start_left: h.rect.x,
                            start_top: h.rect.y,
                            vx,
                            vy,
                            scale,
                            stage: self.state.stage_rect,
                            tile_w: h.rect.w,
                            tile_h: h.rect.h,
                            moved: false,
                            cur_left: h.rect.x,
                            cur_top: h.rect.y,
                        }
                    }
                };
                self.state.drag = Some(drag);
                // Capture the pointer like the original app's setPointerCapture so
                // a drag keeps tracking even when the cursor leaves the window.
                unsafe {
                    SetCapture(hwnd);
                }
                if kind != DragKind::FontScroll && kind != DragKind::MonitorMove {
                    self.apply_drag(hwnd, x, y);
                }
            }
        } else {
            self.state.pressed = None;
        }
        Self::invalidate(hwnd);
    }

    pub fn on_lbutton_up(&mut self, hwnd: HWND, x_px: f32, y_px: f32) {
        let (x, y) = self.logical(x_px, y_px);
        self.state.mouse = (x, y);
        if let Some(drag) = self.state.drag.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            match drag {
                DragState::ClockMove { .. } => {
                    let clock = self.state.app.settings.clock.clone();
                    if let Err(e) = self.state.app.update_clock(clock) {
                        self.state.toast(e);
                    }
                }
                DragState::MonitorMove { id, moved, vx, vy, start_left, start_top, cur_left, cur_top, scale, .. } => {
                    if moved {
                        // Snap to the same 20-unit grid as the original preview.
                        let new_vx = ((vx + (cur_left - start_left) / scale) / 20.0).round() * 20.0;
                        let new_vy = ((vy + (cur_top - start_top) / scale) / 20.0).round() * 20.0;
                        self.state.app.settings.layout.insert(id.clone(), [new_vx, new_vy]);
                        if let Err(e) = self.state.app.save() {
                            self.state.toast(format!("Could not save the preview layout: {e}"));
                        }
                    }
                    // A plain click without movement selects the display, exactly
                    // like the original pointerdown/pointerup handler.
                    self.state.selected_monitor = id;
                }
                _ => {}
            }
            self.state.pressed = None;
            Self::invalidate(hwnd);
            return;
        }
        let pressed = self.state.pressed.take();
        if let Some(act) = pressed {
            let still = self.state.hits.iter().rev().find(|h| h.rect.contains(x, y)).map(|h| h.act == act).unwrap_or(false);
            if still {
                self.act(hwnd, act);
            }
        }
        Self::invalidate(hwnd);
    }

    pub fn on_wheel(&mut self, hwnd: HWND, delta: f32) {
        let (x, y) = self.state.mouse;
        if let Some(Modal::FontPicker { scroll, .. }) = self.state.modal.as_mut() {
            *scroll = (*scroll - delta * 54.0).max(0.0);
            let max = (self.state.app.fonts.len() as f32 * self.state.font_row_h - self.state.font_list_rect.h).max(0.0);
            *scroll = scroll.min(max);
            Self::invalidate(hwnd);
            return;
        }
        if self.state.modal.is_some() {
            return;
        }
        if self.state.page == Page::Clock && self.state.controls_rect.h <= 1.0 {
            // Wheel arrived before the first paint of the Clock page; do not
            // let it leak into page scrolling while the controls geometry is unknown.
            if x > SIDEBAR_W {
                Self::invalidate(hwnd);
            }
            return;
        }
        if self.state.page == Page::Clock && self.state.controls_rect.contains(x, y) {
            let max = (self.state.controls_content_h - self.state.controls_rect.h).max(0.0);
            self.state.controls_scroll = (self.state.controls_scroll - delta * 56.0).clamp(0.0, max);
            Self::invalidate(hwnd);
        } else if x > SIDEBAR_W {
            self.state.scroll = (self.state.scroll - delta * 56.0).clamp(0.0, self.state.max_scroll);
            Self::invalidate(hwnd);
        }
    }

    pub fn on_char(&mut self, hwnd: HWND, ch: u32) {
        let Some(modal) = self.state.modal.as_mut() else { return };
        if ch == 8 {
            match modal {
                Modal::SaveProfile { name } | Modal::RenameProfile { name, .. } => { name.pop(); }
                Modal::FontPicker { query, .. } => { query.pop(); }
                _ => {}
            }
            Self::invalidate(hwnd);
            return;
        }
        if ch < 32 || ch == 127 {
            return;
        }
        if let Some(c) = char::from_u32(ch) {
            match modal {
                Modal::SaveProfile { name } | Modal::RenameProfile { name, .. } => {
                    if name.chars().count() < 60 {
                        name.push(c);
                    }
                }
                Modal::FontPicker { query, .. } => {
                    if query.chars().count() < 40 {
                        query.push(c);
                    }
                }
                _ => {}
            }
            Self::invalidate(hwnd);
        }
    }

    pub fn on_keydown(&mut self, hwnd: HWND, vk: u32) {
        if vk == 0x1B {
            if self.state.drag.is_some() {
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            if self.state.modal.is_some() {
                self.state.focus = None;
            }
            self.state.modal = None;
            self.state.drag = None;
            Self::invalidate(hwnd);
            return;
        }
        if vk == 0x09 {
            let shift = unsafe { GetKeyState(0x10) } < 0;
            self.focus_next(hwnd, shift);
            return;
        }
        if self.state.modal.is_none()
            && matches!(vk, 0x25 | 0x26 | 0x27 | 0x28)
            && self.adjust_focused_slider(hwnd, vk)
        {
            return;
        }
        if vk == 0x0D || vk == 0x20 {
            // With a keyboard-focused button, Enter/Space activates that button.
            // Without focus, Enter keeps its original role of confirming text dialogs
            // and Space still reaches WM_CHAR so names can contain spaces.
            if self.state.focus.is_some() {
                self.activate_focus(hwnd);
                return;
            }
            if vk == 0x0D {
                if let Some(modal) = self.state.modal.clone() {
                    match modal {
                        Modal::SaveProfile { .. } | Modal::RenameProfile { .. } | Modal::DeleteProfile { .. } => {
                            self.act(hwnd, Act::ModalConfirm);
                        }
                        Modal::Message { .. } => {
                            self.act(hwnd, Act::ModalCancel);
                        }
                        _ => {}
                    }
                }
            }
            return;
        }
        if vk == 0x26 || vk == 0x28 {
            if let Some(Modal::FontPicker { scroll, .. }) = self.state.modal.as_mut() {
                *scroll = (*scroll + if vk == 0x28 { 54.0 } else { -54.0 }).max(0.0);
            }
            Self::invalidate(hwnd);
        }
    }

    /// Left/Down and Right/Up adjust the focused drag slider by a small step.
    fn adjust_focused_slider(&mut self, hwnd: HWND, vk: u32) -> bool {
        let Some(key) = self.state.focus.clone() else { return false };
        let Some(idx) = hit_index_for_key(&self.state.hits, &key) else { return false };
        let Some(hit) = self.state.hits.get(idx) else { return false };
        if !matches!(hit.act, Act::Noop) {
            return false;
        }
        let Some(kind) = hit.drag else { return false };
        if !matches!(kind, DragKind::BgAngle | DragKind::FontSize | DragKind::Opacity) {
            return false;
        }
        let up = matches!(vk, 0x27 | 0x26);
        let down = matches!(vk, 0x25 | 0x28);
        if !up && !down {
            return false;
        }
        let dir = if up { 1.0 } else { -1.0 };
        match kind {
            DragKind::BgAngle => {
                let monitor = self.state.selected_monitor.clone();
                let mut bg = self.state.app.display(&monitor).backdrop.unwrap_or_else(|| Backdrop {
                    kind: "gradient".into(),
                    colors: vec![DEFAULT_GRADIENT.1.into(), DEFAULT_GRADIENT.2.into()],
                    angle: DEFAULT_GRADIENT.3,
                });
                if bg.kind != "gradient" {
                    bg.kind = "gradient".into();
                    bg.colors = vec![DEFAULT_GRADIENT.1.into(), DEFAULT_GRADIENT.2.into()];
                }
                let next = ((bg.angle + dir * 5.0).rem_euclid(360.0) * 10.0).round() / 10.0;
                bg.angle = if next >= 360.0 { 0.0 } else { next };
                if let Err(e) = self.state.app.set_backdrop(&monitor, bg) {
                    self.state.toast(e);
                }
            }
            DragKind::FontSize => {
                let mut clock = self.state.app.settings.clock.clone();
                clock.font_size = (clock.font_size + dir * 5.0).clamp(40.0, 720.0).round();
                if let Err(e) = self.state.app.update_clock(clock) {
                    self.state.toast(e);
                }
            }
            DragKind::Opacity => {
                let mut clock = self.state.app.settings.clock.clone();
                let next = ((clock.opacity + dir * 0.05) * 100.0).round() / 100.0;
                clock.opacity = next.clamp(0.10, 1.0);
                if let Err(e) = self.state.app.update_clock(clock) {
                    self.state.toast(e);
                }
            }
            _ => {}
        }
        Self::invalidate(hwnd);
        true
    }

    /// Move keyboard focus to the next (or previous) visible interactive control.
    pub fn focus_next(&mut self, hwnd: HWND, backwards: bool) {
        let keys = focusable_keys(&self.state.hits);
        if keys.is_empty() {
            self.state.focus = None;
            return;
        }
        let current = self.state.focus.as_ref().and_then(|k| keys.iter().position(|x| x == k));
        let next = match current {
            Some(i) if backwards => (i + keys.len() - 1) % keys.len(),
            Some(i) => (i + 1) % keys.len(),
            None if backwards => keys.len() - 1,
            None => 0,
        };
        self.state.focus = Some(keys[next].clone());
        self.state.pressed = None;
        crate::access::notify_focus_state(hwnd, &self.state);
        Self::invalidate(hwnd);
    }

    fn activate_focus(&mut self, hwnd: HWND) {
        let Some(key) = self.state.focus.clone() else { return };
        let Some(idx) = hit_index_for_key(&self.state.hits, &key) else {
            self.state.focus = None;
            return;
        };
        let act = self.state.hits[idx].act.clone();
        if matches!(act, Act::Noop) {
            return;
        }
        self.act(hwnd, act.clone());
        // If the action opened or closed a dialog or changed pages, `act`
        // cleared focus. Otherwise keep the control focused for repeat use.
        let _ = act;
        Self::invalidate(hwnd);
    }

    /// Raw hit indices exposed to MSAA: every actionable control plus the
    /// drag sliders, skipping drawing-only no-op regions.
    pub(crate) fn accessible_hit_indices(&self) -> Vec<usize> {
        self.state
            .hits
            .iter()
            .enumerate()
            .filter(|(_, h)| {
                !matches!(h.act, Act::Noop)
                    || matches!(h.drag, Some(DragKind::BgAngle | DragKind::FontSize | DragKind::Opacity))
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub(crate) fn accessible_focus_raw(&self) -> Option<usize> {
        self.state
            .focus
            .as_ref()
            .and_then(|k| hit_index_for_key(&self.state.hits, k))
    }

    pub(crate) fn accessible_focus_raw_index(&self, raw: usize) -> Option<usize> {
        self.accessible_hit_indices().iter().position(|i| *i == raw)
    }

    pub(crate) fn accessible_set_focus_raw(&mut self, raw: usize) -> bool {
        let Some(key) = key_for_hit_index(&self.state.hits, raw) else { return false };
        self.state.focus = Some(key);
        self.state.pressed = None;
        let hwnd = self.hwnd;
        crate::access::notify_focus_state(hwnd, &self.state);
        if !hwnd.0.is_null() {
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        true
    }

    pub(crate) fn accessible_activate_raw(&mut self, raw: usize) {
        let Some(hit) = self.state.hits.get(raw) else { return };
        let act = hit.act.clone();
        if matches!(act, Act::Noop) {
            return;
        }
        self.state.focus = key_for_hit_index(&self.state.hits, raw);
        let hwnd = self.hwnd;
        self.act(hwnd, act);
        if !hwnd.0.is_null() {
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
    }

    /// OLE drag-enter/drag-over gives screen coordinates. Convert to client
    /// logical coordinates and repaint the target highlight.
    pub fn on_drag_hover_screen(&mut self, hwnd: HWND, sx: i32, sy: i32) {
        let mut pt = POINT { x: sx, y: sy };
        unsafe {
            let _ = ScreenToClient(hwnd, &mut pt);
        }
        let (x, y) = self.logical(pt.x as f32, pt.y as f32);
        self.state.drag_hover = Some((x, y));
        Self::invalidate(hwnd);
    }

    pub fn on_drag_leave(&mut self, hwnd: HWND) {
        if self.state.drag_hover.take().is_some() {
            Self::invalidate(hwnd);
        }
    }

    pub fn on_drop_file_screen(&mut self, hwnd: HWND, sx: i32, sy: i32, path: &str) {
        let mut pt = POINT { x: sx, y: sy };
        unsafe {
            let _ = ScreenToClient(hwnd, &mut pt);
        }
        self.state.drag_hover = None;
        self.on_drop_file(hwnd, pt.x as f32, pt.y as f32, path);
    }

    pub fn on_drop_file(&mut self, hwnd: HWND, x_px: f32, y_px: f32, path: &str) {
        self.state.drag_hover = None;
        let (x, y) = self.logical(x_px, y_px);
        let mut target = None;
        if self.state.page == Page::Displays {
            for (id, r) in &self.state.monitor_rects {
                if r.contains(x, y) {
                    target = Some(id.clone());
                    break;
                }
            }
        }
        let id = target.unwrap_or_else(|| self.state.selected_monitor.clone());
        if id.is_empty() {
            self.state.toast("No display selected.");
        } else {
            match self.state.app.set_wallpaper(&id, path) {
                Ok(()) => {
                    self.state.bg_tabs.insert(id.clone(), BgTab::Image);
                    self.state.selected_monitor = id.clone();
                    self.state.toast(format!("Wallpaper set for {}.", self.state.monitor_label(&id)));
                }
                Err(e) => self.state.toast(e),
            }
        }
        Self::invalidate(hwnd);
    }

    fn apply_drag(&mut self, hwnd: HWND, x: f32, y: f32) {
        let Some(drag) = self.state.drag.clone() else { return };
        match drag {
            DragState::BgAngle { monitor } => {
                let tr = self.state.angle_track;
                let v = ((x - tr.x) / tr.w.max(1.0) * 360.0).clamp(0.0, 360.0).round();
                let mut bg = self.state.app.display(&monitor).backdrop.unwrap_or_else(|| Backdrop { kind: "gradient".into(), colors: vec![DEFAULT_GRADIENT.1.into(), DEFAULT_GRADIENT.2.into()], angle: DEFAULT_GRADIENT.3 });
                if bg.kind != "gradient" {
                    bg.kind = "gradient".into();
                    bg.colors = vec![DEFAULT_GRADIENT.1.into(), DEFAULT_GRADIENT.2.into()];
                    bg.angle = DEFAULT_GRADIENT.3;
                }
                if (bg.angle - v).abs() >= 0.5 {
                    bg.angle = v;
                    if let Err(e) = self.state.app.set_backdrop(&monitor, bg) {
                        self.state.toast(e);
                    }
                }
            }
            DragState::ClockMove { monitor } => {
                let r = self.state.clock_preview_rect;
                if r.w > 10.0 {
                    let px = ((x - r.x) / r.w).clamp(0.04, 0.96);
                    let py = ((y - r.y) / r.h).clamp(0.04, 0.96);
                    self.state.app.settings.clock.pos_x = px;
                    self.state.app.settings.clock.pos_y = py;
                    self.state.clock_drag_dirty = true;
                    let _ = monitor;
                }
            }
            DragState::FontSize { start_x, start_val } => {
                let tr = self.state.size_track;
                let dx = x - start_x;
                let v = (start_val + dx / tr.w.max(1.0) * (720.0 - 60.0)).clamp(60.0, 720.0).round();
                self.state.app.settings.clock.font_size = v;
                self.state.clock_drag_dirty = true;
            }
            DragState::Opacity { start_x, start_val } => {
                let tr = self.state.opacity_track;
                let dx = x - start_x;
                let v = (start_val + dx / tr.w.max(1.0) * 0.9).clamp(0.10, 1.0);
                self.state.app.settings.clock.opacity = (v * 100.0).round() / 100.0;
                self.state.clock_drag_dirty = true;
            }
            DragState::FontScroll { start_y, start_scroll } => {
                if let Some(Modal::FontPicker { scroll, .. }) = self.state.modal.as_mut() {
                    let max = (self.state.app.fonts.len() as f32 * self.state.font_row_h - self.state.font_list_rect.h).max(0.0);
                    *scroll = (start_scroll - (y - start_y)).clamp(0.0, max);
                }
            }
            DragState::MonitorMove { start_x, start_y, start_left, start_top, stage, tile_w, tile_h, .. } => {
                let dx = x - start_x;
                let dy = y - start_y;
                // Same padding as the original drag handler: 6 px left/right,
                // 4 px top, 34 px bottom. Movement only starts past 5 px.
                let min_left = stage.x + 6.0;
                let max_left = (stage.x + stage.w - tile_w - 6.0).max(min_left);
                let min_top = stage.y + 4.0;
                let max_top = (stage.y + stage.h - tile_h - 34.0).max(min_top);
                let clamped_left = (start_left + dx).clamp(min_left, max_left);
                let clamped_top = (start_top + dy).clamp(min_top, max_top);
                if let Some(DragState::MonitorMove { moved, cur_left, cur_top, .. }) = self.state.drag.as_mut() {
                    if !*moved && dx.hypot(dy) < 5.0 {
                        return;
                    }
                    *moved = true;
                    *cur_left = clamped_left;
                    *cur_top = clamped_top;
                }
            }
        }
        let _ = hwnd;
    }

    pub fn act(&mut self, hwnd: HWND, act: Act) {
        let before_page = self.state.page;
        let before_modal = modal_tag(&self.state.modal);
        let hide_after = matches!(act, Act::WinClose | Act::WinMin);
        match act {
            Act::Noop => {}
            Act::WinClose => hide_to_tray(hwnd),
            Act::WinMin => unsafe {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            },
            Act::WinMax => toggle_maximize(hwnd),
            Act::Nav(p) => {
                self.state.page = p;
                self.state.scroll = 0.0;
                self.state.controls_scroll = 0.0;
                self.state.modal = None;
            }
            Act::SelectMonitor(id) => {
                self.state.selected_monitor = id;
            }
            Act::ResetLayout => {
                self.state.app.settings.layout.clear();
                match self.state.app.save() {
                    Ok(()) => self.state.toast("Preview layout reset to match Windows."),
                    Err(e) => self.state.toast(format!("Could not save the preview layout: {e}")),
                }
            }
            Act::BgTab(tab) => {
                let id = self.state.selected_monitor.clone();
                self.state.bg_tabs.insert(id, tab);
            }
            Act::ChooseWallpaper(id) => {
                if let Some(p) = rfd::FileDialog::new()
                    .set_title("Choose a wallpaper image")
                    .add_filter("Images", &["jpg", "jpeg", "jfif", "png", "webp", "bmp", "gif", "tif", "tiff"])
                    .pick_file()
                {
                    match self.state.app.set_wallpaper(&id, &p.to_string_lossy()) {
                        Ok(()) => {
                            self.state.bg_tabs.insert(id.clone(), BgTab::Image);
                            self.state.toast(format!("Wallpaper set for {}.", self.state.monitor_label(&id)));
                        }
                        Err(e) => self.state.toast(e),
                    }
                }
            }
            Act::ClearWallpaper(id) => {
                if let Err(e) = self.state.app.clear_wallpaper(&id) {
                    self.state.toast(e);
                }
            }
            Act::RestoreOriginal(id) => match self.state.app.restore_original_wallpaper(&id) {
                Ok(msg) => self.state.toast(msg),
                Err(e) => self.state.toast(e),
            },
            Act::SetFit(id, fit) => match self.state.app.set_fit(&id, &fit) {
                Ok(()) => self.state.toast("Image fit updated."),
                Err(e) => self.state.toast(e),
            },
            Act::BgSolid(hex) => {
                let id = self.state.selected_monitor.clone();
                if let Err(e) = self.state.app.set_backdrop(&id, Backdrop { kind: "solid".into(), colors: vec![hex], angle: 0.0 }) {
                    self.state.toast(e);
                }
            }
            Act::BgSolidCustom => {
                let id = self.state.selected_monitor.clone();
                let cur = self.state.app.display(&id).backdrop.and_then(|b| b.colors.first().cloned()).unwrap_or_else(|| "#1E293B".into());
                if let Some(col) = pick_color(hwnd, Col::parse(&cur).unwrap_or(Col::hex(0x1E293B))) {
                    let _ = self.state.app.set_backdrop(&id, Backdrop { kind: "solid".into(), colors: vec![col.to_hex()], angle: 0.0 });
                }
            }
            Act::BgGradPreset(i) => {
                let id = self.state.selected_monitor.clone();
                let p = GRADIENT_PRESETS[i.min(GRADIENT_PRESETS.len() - 1)];
                let _ = self.state.app.set_backdrop(&id, Backdrop { kind: "gradient".into(), colors: vec![p.1.into(), p.2.into()], angle: p.3 });
            }
            Act::BgGradFrom | Act::BgGradTo => {
                let id = self.state.selected_monitor.clone();
                let cur = self.state.app.display(&id).backdrop.filter(|b| b.kind == "gradient").unwrap_or_else(|| Backdrop { kind: "gradient".into(), colors: vec![DEFAULT_GRADIENT.1.into(), DEFAULT_GRADIENT.2.into()], angle: DEFAULT_GRADIENT.3 });
                let idx = if matches!(act, Act::BgGradFrom { .. }) { 0 } else { 1 };
                if let Some(col) = pick_color(hwnd, Col::parse(cur.colors.get(idx).map(|s| s.as_str()).unwrap_or("#0F2027")).unwrap_or(Col::hex(0x0F2027))) {
                    let mut b = cur;
                    while b.colors.len() < 2 { b.colors.push(DEFAULT_GRADIENT.2.into()); }
                    b.colors[idx] = col.to_hex();
                    if let Err(e) = self.state.app.set_backdrop(&id, b) {
                        self.state.toast(e);
                    }
                }
            }
            Act::ToggleClock(id) => {
                let on = self.state.app.display(&id).clock_enabled;
                if let Err(e) = self.state.app.set_clock_enabled(&id, !on) {
                    self.state.toast(e);
                } else if !on {
                    self.state.preview_monitor = id;
                }
            }
            Act::OpenClock(id) => {
                self.state.selected_monitor = id.clone();
                self.state.preview_monitor = id;
                self.state.page = Page::Clock;
                self.state.scroll = 0.0;
            }
            Act::PreviewMonitor(id) => {
                self.state.preview_monitor = id;
            }
            Act::PickTemplate(i) => {
                let (id, name, _) = TEMPLATES[i.min(TEMPLATES.len() - 1)];
                if id == "flip" {
                    apply_we_look(&mut self.state);
                    self.state.toast("Wallpaper Engine look applied.");
                } else {
                    let mut c = self.state.app.settings.clock.clone();
                    c.template = Some(id.to_string());
                    c.normalize();
                    if let Err(e) = self.state.app.update_clock(c) {
                        self.state.toast(e);
                    } else {
                        self.state.toast(format!("{name} layout selected."));
                    }
                }
            }
            Act::ClockFlag(flag) => {
                let mut c = self.state.app.settings.clock.clone();
                match flag {
                    ClockFlag::Use24h => c.use_24h = !c.use_24h,
                    ClockFlag::Seconds => c.show_seconds = !c.show_seconds,
                    ClockFlag::Ampm => c.show_ampm = !c.show_ampm,
                    ClockFlag::Date => c.show_date = !c.show_date,
                    ClockFlag::LeadingZero => c.leading_zero = !c.leading_zero,
                }
                if let Err(e) = self.state.app.update_clock(c) {
                    self.state.toast(e);
                }
            }
            Act::SetHour24(v) => {
                let mut c = self.state.app.settings.clock.clone();
                if c.use_24h != v {
                    c.use_24h = v;
                    if let Err(e) = self.state.app.update_clock(c) {
                        self.state.toast(e);
                    }
                }
            }
            Act::Weight(w) => {
                let mut c = self.state.app.settings.clock.clone();
                c.font_weight = w;
                if let Err(e) = self.state.app.update_clock(c) {
                    self.state.toast(e);
                }
            }
            Act::OpenFontPicker => {
                let q = String::new();
                self.state.modal = Some(Modal::FontPicker { query: q, scroll: 0.0 });
                self.state.pressed = None;
            }
            Act::PickFont(name) => {
                let mut c = self.state.app.settings.clock.clone();
                c.font_family = name.clone();
                if let Err(e) = self.state.app.update_clock(c) {
                    self.state.toast(e);
                }
                self.state.modal = None;
            }
            Act::PosPreset(i) => {
                let (px, py) = match i {
                    0 => (0.5, 0.5),
                    1 => (0.22, 0.25),
                    2 => (0.78, 0.25),
                    3 => (0.22, 0.75),
                    _ => (0.78, 0.75),
                };
                let mut c = self.state.app.settings.clock.clone();
                c.pos_x = px;
                c.pos_y = py;
                if let Err(e) = self.state.app.update_clock(c) {
                    self.state.toast(e);
                }
            }
            Act::ClockColorPreset(i) => {
                let (_, hex) = COLOR_PRESETS[i.min(COLOR_PRESETS.len() - 1)];
                let mut c = self.state.app.settings.clock.clone();
                c.color = hex.to_string();
                if let Err(e) = self.state.app.update_clock(c) {
                    self.state.toast(e);
                }
            }
            Act::ClockColorCustom => {
                let cur = self.state.app.settings.clock.color.clone();
                if let Some(col) = pick_color(hwnd, Col::parse(&cur).unwrap_or(TEXT)) {
                    let mut c = self.state.app.settings.clock.clone();
                    c.color = col.to_hex();
                    if let Err(e) = self.state.app.update_clock(c) {
                        self.state.toast(e);
                    }
                }
            }
            Act::ProfileApply(id) => match self.state.app.apply_profile(&id) {
                Ok(msg) => self.state.toast(msg),
                Err(e) => self.state.toast(e),
            },
            Act::ProfileUpdate(id) => match self.state.app.update_profile(&id) {
                Ok(()) => self.state.toast("Profile updated."),
                Err(e) => self.state.toast(e),
            },
            Act::ProfileDelete(id) => {
                let name = self.state.app.settings.profiles.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
                self.state.modal = Some(Modal::DeleteProfile { id, name });
            }
            Act::ProfileRename(id) => {
                let name = self.state.app.settings.profiles.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
                self.state.modal = Some(Modal::RenameProfile { id, name });
            }
            Act::SaveProfile => {
                self.state.modal = Some(Modal::SaveProfile { name: String::new() });
            }
            Act::ToggleStartup => {
                let on = self.state.app.launch_enabled;
                match self.state.app.set_launch_at_startup(!on) {
                    Ok(()) => self.state.toast(if !on { "Launch at startup enabled." } else { "Launch at startup disabled." }),
                    Err(e) => self.state.toast(e),
                }
            }
            Act::SetUiLanguage(value) => {
                if let Err(e) = self.state.app.set_ui_language(&value) {
                    self.state.toast(e);
                }
            }
            Act::ToggleHideFullscreen => {
                let next = !self.state.app.settings.hide_clock_fullscreen;
                self.state.app.settings.hide_clock_fullscreen = next;
                match self.state.app.save() {
                    Ok(()) => {
                        self.state.app.sync_overlays();
                        self.state.toast(if next {
                            "Clock will hide in fullscreen apps."
                        } else {
                            "Clock will stay visible in fullscreen apps."
                        });
                    }
                    Err(e) => self.state.toast(e),
                }
            }
            Act::ExportSetup => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Export Glasspaper setup")
                    .set_file_name("glasspaper-setup.json")
                    .add_filter("Glasspaper setup", &["json"])
                    .save_file()
                {
                    let path = if path.extension().is_none() { path.with_extension("json") } else { path };
                    match self.state.app.export_setup(&path) {
                        Ok(()) => self.state.toast("Setup exported."),
                        Err(e) => self.state.toast(e),
                    }
                }
            }
            Act::ImportSetup => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("Import Glasspaper setup")
                    .add_filter("Glasspaper setup", &["json"])
                    .pick_file()
                {
                    match self.state.app.import_setup(&path) {
                        Ok(msg) => {
                            if !self.state.app.monitors.iter().any(|m| m.id == self.state.selected_monitor) {
                                self.state.selected_monitor = self.state.app.monitors.first().map(|m| m.id.clone()).unwrap_or_default();
                            }
                            if !self.state.app.monitors.iter().any(|m| m.id == self.state.preview_monitor) {
                                self.state.preview_monitor = self.state.selected_monitor.clone();
                            }
                            self.state.images.clear();
                            self.state.toast(msg);
                        }
                        Err(e) => self.state.toast(e),
                    }
                }
            }
            Act::ImportWe => match self.state.app.import_wallpaper_engine() {
                Ok(msg) => self.state.toast(msg),
                Err(e) => self.state.toast(e),
            },
            Act::OpenFolder => {
                if let Err(e) = self.state.app.open_data_folder() {
                    self.state.toast(e);
                }
            }
            Act::ModalConfirm => self.confirm_modal(hwnd),
            Act::ModalCancel => {
                self.state.modal = None;
            }
        }
        // Page switches, dialogs opening/closing and window hide change which
        // controls exist. Drop the old index so focus cannot jump to an unrelated
        // button with the same action on the next view.
        if self.state.page != before_page
            || modal_tag(&self.state.modal) != before_modal
            || hide_after
        {
            self.state.focus = None;
        }
    }

    fn confirm_modal(&mut self, _hwnd: HWND) {
        let Some(modal) = self.state.modal.take() else { return };
        match modal {
            Modal::SaveProfile { name } => match self.state.app.save_profile(&name) {
                Ok(p) => self.state.toast(format!("Saved “{}”.", p.name)),
                Err(e) => {
                    self.state.toast(e);
                    self.state.modal = Some(Modal::SaveProfile { name });
                }
            },
            Modal::RenameProfile { id, name } => match self.state.app.rename_profile(&id, &name) {
                Ok(()) => self.state.toast("Profile renamed."),
                Err(e) => {
                    self.state.toast(e);
                    self.state.modal = Some(Modal::RenameProfile { id, name });
                }
            },
            Modal::DeleteProfile { id, .. } => match self.state.app.delete_profile(&id) {
                Ok(()) => self.state.toast("Profile deleted."),
                Err(e) => self.state.toast(e),
            },
            Modal::FontPicker { query, scroll } => {
                self.state.modal = Some(Modal::FontPicker { query, scroll });
            }
            Modal::Message { .. } => {}
        }
    }
}

fn apply_we_look(s: &mut UiState) {
    let mut c = s.app.settings.clock.clone();
    c.template = Some("flip".into());
    c.font_family = "Arial".into();
    c.font_weight = 700;
    c.font_size = 600.0;
    c.color = "#8A8A8A".into();
    c.opacity = 1.0;
    c.use_24h = false;
    c.show_seconds = false;
    c.show_ampm = true;
    c.show_date = false;
    c.leading_zero = false;
    c.pos_x = 0.5;
    c.pos_y = 0.5;
    c.style = "clean".into();
    let display = s.app.display(&s.preview_monitor);
    if display.clock_enabled {
        let _ = s.app.set_backdrop(&s.preview_monitor, Backdrop { kind: "solid".into(), colors: vec!["#000000".into()], angle: 0.0 });
    }
    if let Err(e) = s.app.update_clock(c) {
        s.toast(e);
    }
}

fn pick_color(hwnd: HWND, current: Col) -> Option<Col> {
    use windows::Win32::UI::Controls::Dialogs::{ChooseColorW, CHOOSECOLORW, CC_FULLOPEN, CC_RGBINIT};
    unsafe {
        let mut custom = [COLORREF(0); 16];
        let to_bgr = |c: Col| -> u32 {
            ((c.r.clamp(0.0, 1.0) * 255.0).round() as u32) | (((c.g.clamp(0.0, 1.0) * 255.0).round() as u32) << 8) | (((c.b.clamp(0.0, 1.0) * 255.0).round() as u32) << 16)
        };
        let mut cc = CHOOSECOLORW {
            lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: hwnd,
            rgbResult: COLORREF(to_bgr(current)),
            lpCustColors: custom.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            ..Default::default()
        };
        if ChooseColorW(&mut cc).as_bool() {
            let v = cc.rgbResult.0;
            Some(Col::new((v & 0xff) as f32 / 255.0, ((v >> 8) & 0xff) as f32 / 255.0, ((v >> 16) & 0xff) as f32 / 255.0, 1.0))
        } else {
            None
        }
    }
}

fn make_background(g: &Gfx, w: i32, h: i32) -> ID2D1Bitmap {
    let w = w.max(1) as usize;
    let h = h.max(1) as usize;
    let mut buf = vec![0u8; w * h * 4];
    let dpi = g.dpi_scale.max(0.1);
    // Compute the gradient/glows in logical 96-DPI coordinates so the
    // backdrop looks identical at every Windows display scale.
    let wf = w as f32 / dpi;
    let hf = h as f32 / dpi;
    let rad = 145f32.to_radians();
    let dx = rad.sin();
    let dy = -rad.cos();
    let len = (wf * dx.abs() + hf * dy.abs()).max(1.0);
    let c0 = (17.0f32 / 255.0, 22.0 / 255.0, 41.0 / 255.0);
    let c1 = (10.0f32 / 255.0, 13.0 / 255.0, 24.0 / 255.0);
    let c2 = (12.0f32 / 255.0, 16.0 / 255.0, 28.0 / 255.0);
    let glows: [(f32, f32, f32, f32, f32, f32, f32, f32); 3] = [
        (-0.04, -0.04, 900.0, 520.0, 87.0, 118.0, 255.0, 0.30),
        (1.04, 0.04, 760.0, 520.0, 49.0, 190.0, 190.0, 0.17),
        (0.72, 1.10, 680.0, 520.0, 163.0, 92.0, 255.0, 0.15),
    ];
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    for y in 0..h {
        for x in 0..w {
            let fx = (x as f32 + 0.5) / dpi;
            let fy = (y as f32 + 0.5) / dpi;
            let p = (((fx - cx) * dx + (fy - cy) * dy) / len + 0.5).clamp(0.0, 1.0);
            let mut col = if p < 0.54 {
                let t = p / 0.54;
                (c0.0 + (c1.0 - c0.0) * t, c0.1 + (c1.1 - c0.1) * t, c0.2 + (c1.2 - c0.2) * t)
            } else {
                let t = (p - 0.54) / 0.46;
                (c1.0 + (c2.0 - c1.0) * t, c1.1 + (c2.1 - c1.1) * t, c1.2 + (c2.2 - c1.2) * t)
            };
            for (gi, gl) in glows.iter().enumerate() {
                if gi == 2 { continue; } // applied below in reverse order
                let _ = gl;
            }
            for gl in glows.iter().rev() {
                let gx = wf * gl.0;
                let gy = hf * gl.1;
                let d = (((fx - gx) / gl.2).powi(2) + ((fy - gy) / gl.3).powi(2)).sqrt();
                let stop = match gl.4 as i32 { 87 => 0.62, 49 => 0.58, _ => 0.62 };
                let a = gl.7 * (1.0 - (d / stop).clamp(0.0, 1.0));
                if a > 0.0 {
                    let (gr, gg, gb) = (gl.4 / 255.0, gl.5 / 255.0, gl.6 / 255.0);
                    col.0 += (gr - col.0) * a;
                    col.1 += (gg - col.1) * a;
                    col.2 += (gb - col.2) * a;
                }
            }
            let n = (((x * 374761393 + y * 668265263) as u32).wrapping_mul(1274126177) >> 24) as f32 / 255.0 - 0.5;
            let grain = n * 0.018;
            let idx = (y * w + x) * 4;
            let rr = ((col.0 + grain).clamp(0.0, 1.0) * 255.0).round() as u8;
            let gg = ((col.1 + grain).clamp(0.0, 1.0) * 255.0).round() as u8;
            let bb = ((col.2 + grain).clamp(0.0, 1.0) * 255.0).round() as u8;
            buf[idx] = bb;
            buf[idx + 1] = gg;
            buf[idx + 2] = rr;
            buf[idx + 3] = 255;
        }
    }
    let props = windows::Win32::Graphics::Direct2D::D2D1_BITMAP_PROPERTIES {
        pixelFormat: windows::Win32::Graphics::Direct2D::Common::D2D1_PIXEL_FORMAT {
            format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: windows::Win32::Graphics::Direct2D::Common::D2D1_ALPHA_MODE_IGNORE,
        },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    let size = D2D_SIZE_U { width: w as u32, height: h as u32 };
    unsafe { g.rt().CreateBitmap(size, Some(buf.as_ptr() as *const std::ffi::c_void), w as u32 * 4, &props).expect("background bitmap") }
}

fn make_stage_bg(g: &Gfx, w: i32, h: i32) -> ID2D1Bitmap {
    let w = w.max(1) as usize;
    let h = h.max(1) as usize;
    let mut buf = vec![0u8; w * h * 4];
    let dpi = g.dpi_scale.max(0.1);
    let wf = w as f32 / dpi;
    let hf = h as f32 / dpi;
    for y in 0..h {
        for x in 0..w {
            let fx = (x as f32 + 0.5) / dpi;
            let fy = (y as f32 + 0.5) / dpi;
            // radial-gradient(120% 140% at 50% 0%, rgba(69,92,160,.18), transparent 55%), rgba(4,7,14,.48)
            let d = (((fx - wf * 0.5) / (wf * 1.2)).powi(2) + ((fy - 0.0) / (hf * 1.4)).powi(2)).sqrt();
            let a = 0.18 * (1.0 - (d / 0.55).clamp(0.0, 1.0));
            let mut r = 4.0 / 255.0 * 0.48 + (69.0 / 255.0) * a * 0.48 * 0.7;
            let mut gg = 7.0 / 255.0 * 0.48 + (92.0 / 255.0) * a * 0.48 * 0.7;
            let mut b = 14.0 / 255.0 * 0.48 + (160.0 / 255.0) * a * 0.48 * 0.7;
            // dot grid, 18px pitch, radial mask
            let gx = fx % 18.0;
            let gy = fy % 18.0;
            if gx < 1.2 && gy < 1.2 {
                let md = (((fx - wf * 0.5) / (wf * 0.8)).powi(2) + ((fy - hf * 0.5) / (hf * 0.9)).powi(2)).sqrt();
                let mask = 1.0 - ((md - 0.30) / 0.70).clamp(0.0, 1.0);
                let da = 0.09 * 0.7 * mask * 0.6;
                r += (1.0 - r) * da;
                gg += (1.0 - gg) * da;
                b += (1.0 - b) * da;
            }
            let idx = (y * w + x) * 4;
            // stage is semi-transparent over the window background: write premultiplied BGRA
            let a_out = 0.60f32;
            let pr = (r as f32) / a_out;
            let pg = (gg as f32) / a_out;
            let pb = (b as f32) / a_out;
            buf[idx] = (pb.clamp(0.0, 1.0) * 255.0 * a_out).round() as u8;
            buf[idx + 1] = (pg.clamp(0.0, 1.0) * 255.0 * a_out).round() as u8;
            buf[idx + 2] = (pr.clamp(0.0, 1.0) * 255.0 * a_out).round() as u8;
            buf[idx + 3] = (a_out * 255.0).round() as u8;
        }
    }
    let props = windows::Win32::Graphics::Direct2D::D2D1_BITMAP_PROPERTIES {
        pixelFormat: windows::Win32::Graphics::Direct2D::Common::D2D1_PIXEL_FORMAT {
            format: windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: windows::Win32::Graphics::Direct2D::Common::D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    let size = D2D_SIZE_U { width: w as u32, height: h as u32 };
    unsafe { g.rt().CreateBitmap(size, Some(buf.as_ptr() as *const std::ffi::c_void), w as u32 * 4, &props).expect("stage bitmap") }
}

include!("ui_pages.rs");

#[cfg(test)]
mod focus_tests {
    use super::*;

    fn hit(x: f32, act: Act, drag: Option<DragKind>) -> Hit {
        Hit { rect: Rect::new(x, 0.0, 40.0, 20.0), act, drag }
    }

    #[test]
    fn tab_order_skips_noop_regions_and_keeps_duplicate_actions_separate() {
        let hits = vec![
            hit(0.0, Act::Noop, None),
            hit(50.0, Act::SaveProfile, None),
            hit(100.0, Act::SaveProfile, None),
            hit(150.0, Act::ToggleStartup, None),
            hit(200.0, Act::Noop, Some(DragKind::BgAngle)),
        ];
        let keys = focusable_keys(&hits);
        assert_eq!(keys.len(), 4);
        assert_eq!(keys[0], FocusKey { act: Act::SaveProfile, occurrence: 0 });
        assert_eq!(keys[1], FocusKey { act: Act::SaveProfile, occurrence: 1 });
        assert_eq!(keys[2].act, Act::ToggleStartup);
        assert_eq!(keys[3].act, Act::Noop);
        assert_eq!(keys[3].occurrence, 1, "drawing-only and slider Noop hits keep separate occurrences");
        assert_eq!(hit_index_for_key(&hits, &keys[0]), Some(1));
        assert_eq!(hit_index_for_key(&hits, &keys[1]), Some(2));
        assert_eq!(hit_index_for_key(&hits, &keys[2]), Some(3));
        assert_eq!(hit_index_for_key(&hits, &keys[3]), Some(4));
    }

    #[test]
    fn sliders_become_tab_stops_while_drawing_only_hits_stay_out() {
        let hits = vec![
            hit(0.0, Act::Noop, None),
            hit(100.0, Act::Noop, Some(DragKind::BgAngle)),
        ];
        let keys = focusable_keys(&hits);
        assert_eq!(keys.len(), 1);
        assert_eq!(hit_index_for_key(&hits, &keys[0]), Some(1));
        let key = key_for_hit_index(&hits, 1).expect("slider focus key");
        assert_eq!(key, keys[0]);
        assert_eq!(key.act, Act::Noop);
        assert!(key_for_hit_index(&hits, 0).is_none());
    }

    #[test]
    fn tiny_or_hidden_hits_are_not_focusable() {
        let mut tiny = hit(0.0, Act::SaveProfile, None);
        tiny.rect.w = 1.0;
        assert!(focusable_keys(&[tiny]).is_empty());
    }
}
