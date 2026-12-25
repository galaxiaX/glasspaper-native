#![allow(dead_code)]
use crate::winutil::wide;
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Brush, ID2D1DCRenderTarget, ID2D1Factory, ID2D1GradientStopCollection,
    ID2D1SolidColorBrush, ID2D1StrokeStyle, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_DRAW_TEXT_OPTIONS_CLIP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE,
    D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES, D2D1_CAP_STYLE_ROUND, D2D1_LINE_JOIN_ROUND,
    D2D1_DASH_STYLE_SOLID, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
};
use windows_numerics::Vector2;
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteFactory6, IDWriteFontCollection, IDWriteTextFormat,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_AXIS_TAG_OPTICAL_SIZE, DWRITE_FONT_AXIS_TAG_WEIGHT,
    DWRITE_FONT_AXIS_VALUE, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_MEASURING_MODE_NATURAL,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
    RGBQUAD, SRCCOPY,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn from_ltrb(l: f32, t: f32, r: f32, b: f32) -> Self {
        Self { x: l, y: t, w: r - l, h: b - t }
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn inset(&self, dx: f32, dy: f32) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            w: self.w - 2.0 * dx,
            h: self.h - 2.0 * dy,
        }
    }
    pub fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.x + self.w,
            bottom: self.y + self.h,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Col {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Col {
    pub const BLACK: Col = Col::new(0.0, 0.0, 0.0, 1.0);
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
    pub const fn hex(v: u32) -> Self {
        Self::new(
            ((v >> 16) & 0xff) as f32 / 255.0,
            ((v >> 8) & 0xff) as f32 / 255.0,
            (v & 0xff) as f32 / 255.0,
            1.0,
        )
    }
    pub fn parse(s: &str) -> Option<Self> {
        let h = s.trim().trim_start_matches('#');
        if h.len() != 6 {
            return None;
        }
        u32::from_str_radix(h, 16).ok().map(Self::hex)
    }
    pub fn white(a: f32) -> Self {
        Self::new(1.0, 1.0, 1.0, a)
    }
    pub fn black(a: f32) -> Self {
        Self::new(0.0, 0.0, 0.0, a)
    }
    pub fn with_a(self, a: f32) -> Self {
        Self { a, ..self }
    }
    pub fn fade(self, k: f32) -> Self {
        Self { a: self.a * k, ..self }
    }
    pub fn mix(self, other: Col, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
            a: self.a + (other.a - self.a) * t,
        }
    }
    pub fn d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F { r: self.r, g: self.g, b: self.b, a: self.a }
    }
    pub fn to_hex(self) -> String {
        format!(
            "#{:02X}{:02X}{:02X}",
            (self.r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (self.b.clamp(0.0, 1.0) * 255.0).round() as u8
        )
    }
    pub fn luma(self) -> f32 {
        0.299 * self.r + 0.587 * self.g + 0.114 * self.b
    }
}

pub const BLACK: Col = Col::new(0.0, 0.0, 0.0, 1.0);
pub const TEXT: Col = Col::hex(0xf3f5fb);
pub const TEXT2: Col = Col::hex(0xb9c1d6);
pub const MUTED: Col = Col::hex(0x808ba6);
pub const LINE: Col = Col::new(1.0, 1.0, 1.0, 0.09);
pub const LINE_STRONG: Col = Col::new(1.0, 1.0, 1.0, 0.16);
pub const PANEL: Col = Col::new(1.0, 1.0, 1.0, 0.055);
pub const ACCENT: Col = Col::hex(0x7cb9ff);
pub const ACCENT2: Col = Col::hex(0x8e8dff);
pub const MINT: Col = Col::hex(0x7ee2cf);
pub const AMBER: Col = Col::hex(0xffcf8a);
pub const DANGER: Col = Col::hex(0xff7d7d);
pub const BG_BASE: Col = Col::hex(0x0a0d18);
/// Logical name used by every settings-window draw call. The real UI face is
/// the bundled Inter Variable font from the original app, loaded privately
/// through DirectWrite so nothing has to be installed system-wide.
pub const UI_FONT: &str = "Inter";
const UI_FONT_BUNDLED: &str = "Inter Variable";
const UI_FONT_FALLBACK: &str = "Inter Seed TH";
const INTER_TTF: &[u8] = include_bytes!("../assets/InterVariable.ttf");

fn ensure_bundled_inter() -> Result<std::path::PathBuf, String> {
    let dir = crate::settings::data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("create font cache dir: {e}"))?;
    let path = dir.join("InterVariable.ttf");
    let up_to_date = std::fs::metadata(&path).map(|m| m.len() == INTER_TTF.len() as u64).unwrap_or(false);
    if !up_to_date {
        std::fs::write(&path, INTER_TTF).map_err(|e| format!("write bundled font: {e}"))?;
    }
    Ok(path)
}

fn load_bundled_inter(factory: &IDWriteFactory6) -> Result<IDWriteFontCollection, String> {
    let path = ensure_bundled_inter()?;
    let wide_path = wide(&path.to_string_lossy());
    unsafe {
        let builder = factory.CreateFontSetBuilder().map_err(|e| e.to_string())?;
        builder.AddFontFile(PCWSTR(wide_path.as_ptr())).map_err(|e| e.to_string())?;
        let set = builder.CreateFontSet().map_err(|e| e.to_string())?;
        let collection = factory
            .CreateFontCollectionFromFontSet(&set, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC)
            .map_err(|e| e.to_string())?;
        collection.cast::<IDWriteFontCollection>().map_err(|e| e.to_string())
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct FmtKey {
    family: String,
    size_x10: u32,
    weight: u16,
    align: u8,
}

pub struct Gfx {
    rt: ID2D1DCRenderTarget,
    dwrite: IDWriteFactory,
    dwrite6: Option<IDWriteFactory6>,
    ui_collection: Option<IDWriteFontCollection>,
    ui_family: &'static str,
    factory: ID2D1Factory,
    fmts: HashMap<FmtKey, IDWriteTextFormat>,
    round_style: Option<ID2D1StrokeStyle>,
    mem_dc: HDC,
    dib: HBITMAP,
    old_bmp: HGDIOBJ,
    screen_dc: HDC,
    pub w_px: i32,
    pub h_px: i32,
    pub dpi_scale: f32,
    thai: bool,
}

impl Drop for Gfx {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mem_dc, self.old_bmp);
            let _ = DeleteObject(HGDIOBJ(self.dib.0));
            let _ = DeleteDC(self.mem_dc);
            ReleaseDC(None, self.screen_dc);
        }
    }
}

impl Gfx {
    pub fn new(w_px: i32, h_px: i32, dpi_scale: f32) -> Result<Self, String> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                .map_err(|e| format!("D2D1CreateFactory failed: {e}"))?;
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DWriteCreateFactory failed: {e}"))?;
            let dwrite6 = dwrite.cast::<IDWriteFactory6>().ok();
            let (ui_collection, ui_family) = match dwrite6.as_ref().map(load_bundled_inter) {
                Some(Ok(collection)) => (Some(collection), UI_FONT_BUNDLED),
                Some(Err(err)) => {
                    eprintln!("Glasspaper Native: bundled Inter unavailable ({err}); using {UI_FONT_FALLBACK}");
                    (None, UI_FONT_FALLBACK)
                }
                None => (None, UI_FONT_FALLBACK),
            };
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(Some(screen_dc));
            let w = w_px.max(1);
            let h = h_px.max(1);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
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
            let old_bmp = SelectObject(mem_dc, HGDIOBJ(dib.0));
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96.0 * dpi_scale,
                dpiY: 96.0 * dpi_scale,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = factory
                .CreateDCRenderTarget(&props)
                .map_err(|e| format!("CreateDCRenderTarget failed: {e}"))?;
            let bounds = RECT { left: 0, top: 0, right: w, bottom: h };
            rt.BindDC(mem_dc, &bounds).map_err(|e| format!("BindDC failed: {e}"))?;
            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                dashCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                miterLimit: 4.0,
                dashStyle: D2D1_DASH_STYLE_SOLID,
                dashOffset: 0.0,
            };
            let round_style = factory.CreateStrokeStyle(&stroke_props, None).ok();
            Ok(Self {
                rt,
                dwrite,
                dwrite6,
                ui_collection,
                ui_family,
                factory,
                fmts: HashMap::new(),
                round_style,
                mem_dc,
                dib,
                old_bmp,
                screen_dc,
                w_px: w,
                h_px: h,
                dpi_scale,
                thai: false,
            })
        }
    }

    /// Switch interface text localization; Thai strings use Leelawadee UI,
    /// which ships with Windows 10/11 and has full Thai glyph coverage.
    pub fn set_thai(&mut self, thai: bool) {
        self.thai = thai;
    }

    pub fn resize(&mut self, w_px: i32, h_px: i32, dpi_scale: f32) {
        let w = w_px.max(1);
        let h = h_px.max(1);
        if w == self.w_px && h == self.h_px && (dpi_scale - self.dpi_scale).abs() < 0.001 {
            return;
        }
        unsafe {
            SelectObject(self.mem_dc, self.old_bmp);
            let _ = DeleteObject(HGDIOBJ(self.dib.0));
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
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
            if let Ok(dib) = CreateDIBSection(Some(self.mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
                self.dib = dib;
                self.old_bmp = SelectObject(self.mem_dc, HGDIOBJ(dib.0));
                let bounds = RECT { left: 0, top: 0, right: w, bottom: h };
                let _ = self.rt.BindDC(self.mem_dc, &bounds);
                self.rt.SetDpi(96.0 * dpi_scale, 96.0 * dpi_scale);
                self.w_px = w;
                self.h_px = h;
                self.dpi_scale = dpi_scale;
            }
        }
    }

    pub fn dwrite(&self) -> &IDWriteFactory {
        &self.dwrite
    }

    pub fn factory(&self) -> &ID2D1Factory {
        &self.factory
    }

    pub fn rt(&self) -> &ID2D1DCRenderTarget {
        &self.rt
    }

    pub fn begin(&self, base: Col) {
        unsafe {
            self.rt.BeginDraw();
            self.rt.SetTextAntialiasMode(windows::Win32::Graphics::Direct2D::D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.rt.SetAntialiasMode(windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            self.rt.Clear(Some(&base.d2d()));
        }
    }

    pub fn end(&self) {
        unsafe {
            let _ = self.rt.EndDraw(None, None);
        }
    }

    pub fn present(&self, hwnd: windows::Win32::Foundation::HWND) {
        unsafe {
            let dc = GetDC(Some(hwnd));
            let _ = BitBlt(dc, 0, 0, self.w_px, self.h_px, Some(self.mem_dc), 0, 0, SRCCOPY);
            ReleaseDC(Some(hwnd), dc);
        }
    }

    pub fn push_clip(&self, r: Rect) {
        unsafe {
            self.rt.PushAxisAlignedClip(&r.d2d(), windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    pub fn pop_clip(&self) {
        unsafe {
            self.rt.PopAxisAlignedClip();
        }
    }

    fn solid(&self, c: Col) -> ID2D1SolidColorBrush {
        unsafe { self.rt.CreateSolidColorBrush(&c.d2d(), None).expect("solid brush") }
    }

    pub fn fill_rect(&self, r: Rect, c: Col) {
        if c.a <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let b = self.solid(c);
        unsafe {
            self.rt.FillRectangle(&r.d2d(), &b);
        }
    }

    pub fn fill_round(&self, r: Rect, radius: f32, c: Col) {
        if c.a <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let radius = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        let b = self.solid(c);
        let rr = D2D1_ROUNDED_RECT {
            rect: r.d2d(),
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.rt.FillRoundedRectangle(&rr, &b);
        }
    }

    pub fn stroke_round(&self, r: Rect, radius: f32, c: Col, width: f32) {
        if c.a <= 0.0 || r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let radius = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        let b = self.solid(c);
        let rr = D2D1_ROUNDED_RECT {
            rect: r.d2d(),
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.rt.DrawRoundedRectangle(&rr, &b, width, self.round_style.as_ref());
        }
    }

    pub fn stroke_round_dashed(&self, r: Rect, radius: f32, c: Col, width: f32) {
        // Approximate dashed border with a soft solid outline (used for the "save another look" tile).
        self.stroke_round(r, radius, c, width);
    }

    fn linear(&self, start: Vector2, end: Vector2, stops: &[(f32, Col)]) -> windows::Win32::Graphics::Direct2D::ID2D1LinearGradientBrush {
        let d2d_stops: Vec<D2D1_GRADIENT_STOP> = stops
            .iter()
            .map(|(p, c)| D2D1_GRADIENT_STOP { position: *p, color: c.d2d() })
            .collect();
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: start, endPoint: end };
        unsafe {
            let collection: ID2D1GradientStopCollection = self
                .rt
                .CreateGradientStopCollection(&d2d_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
                .expect("gradient stops");
            self.rt
                .CreateLinearGradientBrush(&props, None, &collection)
                .expect("linear brush")
        }
    }

    pub fn fill_round_vgrad(&self, r: Rect, radius: f32, top: Col, bottom: Col) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let radius = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        let brush = self.linear(
            Vector2 { X: r.x, Y: r.y },
            Vector2 { X: r.x, Y: r.y + r.h },
            &[(0.0, top), (1.0, bottom)],
        );
        let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius };
        unsafe {
            self.rt.FillRoundedRectangle(&rr, &brush);
        }
    }

    /// CSS-style linear gradient: angle in degrees (0 = bottom-to-top, 90 = left-to-right).
    pub fn fill_gradient_angle(&self, r: Rect, radius: f32, from: Col, to: Col, angle_deg: f32) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let rad = angle_deg.to_radians();
        let dx = rad.sin();
        let dy = -rad.cos();
        let half = (r.w * dx.abs() + r.h * dy.abs()) * 0.5;
        let cx = r.x + r.w * 0.5;
        let cy = r.y + r.h * 0.5;
        let brush = self.linear(
            Vector2 { X: cx - dx * half, Y: cy - dy * half },
            Vector2 { X: cx + dx * half, Y: cy + dy * half },
            &[(0.0, from), (1.0, to)],
        );
        let radius = radius.min(r.w * 0.5).min(r.h * 0.5).max(0.0);
        let rr = D2D1_ROUNDED_RECT { rect: r.d2d(), radiusX: radius, radiusY: radius };
        unsafe {
            self.rt.FillRoundedRectangle(&rr, &brush);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, c: Col) {
        if c.a <= 0.0 || r <= 0.0 {
            return;
        }
        let b = self.solid(c);
        let e = D2D1_ELLIPSE {
            point: Vector2 { X: cx, Y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.rt.FillEllipse(&e, &b);
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, r: f32, c: Col, width: f32) {
        if c.a <= 0.0 || r <= 0.0 {
            return;
        }
        let b = self.solid(c);
        let e = D2D1_ELLIPSE {
            point: Vector2 { X: cx, Y: cy },
            radiusX: r,
            radiusY: r,
        };
        unsafe {
            self.rt.DrawEllipse(&e, &b, width, self.round_style.as_ref());
        }
    }

    pub fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32, c: Col, width: f32) {
        if c.a <= 0.0 {
            return;
        }
        let b = self.solid(c);
        unsafe {
            self.rt.DrawLine(
                Vector2 { X: x1, Y: y1 },
                Vector2 { X: x2, Y: y2 },
                &b,
                width,
                self.round_style.as_ref(),
            );
        }
    }

    fn format(&mut self, family: &str, size: f32, weight: u32, align: u8) -> IDWriteTextFormat {
        let bundled_ui = family == UI_FONT;
        let actual_family = if bundled_ui { self.ui_family } else { family };
        let key = FmtKey {
            family: actual_family.to_string(),
            size_x10: (size * 10.0).round().max(10.0) as u32,
            weight: weight.min(950) as u16,
            align,
        };
        if let Some(f) = self.fmts.get(&key) {
            return f.clone();
        }
        let f = unsafe {
            let fam = wide(actual_family);
            let plain = |name: &str| -> windows::core::Result<IDWriteTextFormat> {
                let wname = wide(name);
                self.dwrite.CreateTextFormat(
                    PCWSTR(wname.as_ptr()),
                    None,
                    DWRITE_FONT_WEIGHT(weight as i32),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    windows::core::w!("en-us"),
                )
            };
            let mut made: Option<IDWriteTextFormat> = None;
            if bundled_ui {
                if let (Some(f6), Some(collection)) = (self.dwrite6.as_ref(), self.ui_collection.as_ref()) {
                    // Inter is a variable font: feed the exact weight axis (450, 550, 650 ...)
                    // and optical-size axis so DirectWrite matches CSS variable-font rendering.
                    let axes = [
                        DWRITE_FONT_AXIS_VALUE { axisTag: DWRITE_FONT_AXIS_TAG_WEIGHT, value: weight.min(950) as f32 },
                        DWRITE_FONT_AXIS_VALUE { axisTag: DWRITE_FONT_AXIS_TAG_OPTICAL_SIZE, value: size.clamp(14.0, 32.0) },
                    ];
                    if let Ok(tf3) = f6.CreateTextFormat(PCWSTR(fam.as_ptr()), collection, &axes, size, windows::core::w!("en-us")) {
                        made = tf3.cast::<IDWriteTextFormat>().ok();
                    }
                    if made.is_none() {
                        made = self
                            .dwrite
                            .CreateTextFormat(
                                PCWSTR(fam.as_ptr()),
                                Some(collection),
                                DWRITE_FONT_WEIGHT(weight as i32),
                                DWRITE_FONT_STYLE_NORMAL,
                                DWRITE_FONT_STRETCH_NORMAL,
                                size,
                                windows::core::w!("en-us"),
                            )
                            .ok();
                    }
                }
                if made.is_none() {
                    made = plain(UI_FONT_FALLBACK).ok();
                }
            }
            let fmt = made
                .or_else(|| plain(actual_family).ok())
                .or_else(|| plain("Segoe UI").ok())
                .expect("fallback font");
            let ta = match align {
                1 => DWRITE_TEXT_ALIGNMENT_CENTER,
                2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            };
            let _ = fmt.SetTextAlignment(ta);
            let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            fmt
        };
        self.fmts.insert(key, f.clone());
        f
    }

    /// Draw a single line of text vertically centred in `rect`, aligned horizontally.
    pub fn text_in(&mut self, rect: Rect, text: &str, size: f32, weight: u32, color: Col, align: u8, family: &str) {
        self.text_in_flags(rect, text, size, weight, color, align, family, false)
    }

    pub fn text_in_flags(&mut self, rect: Rect, text: &str, size: f32, weight: u32, color: Col, align: u8, family: &str, clip: bool) {
        if text.is_empty() || color.a <= 0.0 {
            return;
        }
        let localized = if self.thai { crate::i18n::translate(text) } else { std::borrow::Cow::Borrowed(text) };
        let shown: &str = localized.as_ref();
        let use_family = if self.thai && family == UI_FONT && crate::i18n::contains_thai(shown) {
            "Leelawadee UI"
        } else {
            family
        };
        let fmt = self.format(use_family, size, weight, align);
        let brush = self.solid(color);
        let units: Vec<u16> = shown.encode_utf16().collect();
        let d2d = rect.d2d();
        unsafe {
            self.rt.DrawText(
                &units,
                &fmt,
                &d2d,
                &brush.cast::<ID2D1Brush>().unwrap(),
                if clip { D2D1_DRAW_TEXT_OPTIONS_CLIP } else { D2D1_DRAW_TEXT_OPTIONS_NONE },
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    pub fn text(&mut self, x: f32, cy: f32, text: &str, size: f32, weight: u32, color: Col, family: &str) {
        let h = size * 1.5;
        let r = Rect::new(x, cy - h * 0.5, 780.0, h);
        self.text_in(r, text, size, weight, color, 0, family);
    }

    pub fn text_w(&mut self, right: f32, cy: f32, text: &str, size: f32, weight: u32, color: Col, family: &str) {
        let h = size * 1.5;
        let r = Rect::new(right - 780.0, cy - h * 0.5, 780.0, h);
        self.text_in(r, text, size, weight, color, 2, family);
    }

    pub fn text_c(&mut self, cx: f32, cy: f32, text: &str, size: f32, weight: u32, color: Col, family: &str) {
        let h = size * 1.5;
        let r = Rect::new(cx - 400.0, cy - h * 0.5, 800.0, h);
        self.text_in(r, text, size, weight, color, 1, family);
    }

    /// Left-aligned block of lines with explicit line height.
    pub fn text_lines(&mut self, x: f32, top: f32, lines: &[&str], size: f32, weight: u32, color: Col, line_height: f32, family: &str) {
        for (i, line) in lines.iter().enumerate() {
            let r = Rect::new(x, top + i as f32 * line_height, 900.0, line_height);
            self.text_in(r, line, size, weight, color, 0, family);
        }
    }

    pub fn text_width(&mut self, text: &str, size: f32, weight: u32, family: &str) -> f32 {
        use windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_METRICS;
        let localized = if self.thai { crate::i18n::translate(text) } else { std::borrow::Cow::Borrowed(text) };
        let shown: &str = localized.as_ref();
        let use_family = if self.thai && family == UI_FONT && crate::i18n::contains_thai(shown) {
            "Leelawadee UI"
        } else {
            family
        };
        let fmt = self.format(use_family, size, weight, 0);
        let units: Vec<u16> = shown.encode_utf16().collect();
        unsafe {
            if let Ok(layout) = self.dwrite.CreateTextLayout(&units, &fmt, 4000.0, 200.0) {
                let mut m = DWRITE_TEXT_METRICS::default();
                if layout.GetMetrics(&mut m).is_ok() {
                    return m.widthIncludingTrailingWhitespace.max(m.width);
                }
            }
        }
        shown.chars().count() as f32 * size * 0.58
    }
}

/// Draw an RGBA (straight alpha, top-down) image as a rounded-corner bitmap.
pub fn round_image_rgba(rgba: &mut [u8], w: usize, h: usize, radius: f32) {
    if radius <= 0.0 {
        return;
    }
    let r = radius.min(w as f32 * 0.5).min(h as f32 * 0.5);
    if r <= 0.0 {
        return;
    }
    for y in 0..h {
        for x in 0..w {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let dx = if fx < r { r - fx } else if fx > w as f32 - r { fx - (w as f32 - r) } else { 0.0 };
            let dy = if fy < r { r - fy } else if fy > h as f32 - r { fy - (h as f32 - r) } else { 0.0 };
            if dx > 0.0 && dy > 0.0 {
                let d = (dx * dx + dy * dy).sqrt();
                let a = (r - d + 0.5).clamp(0.0, 1.0);
                let idx = (y * w + x) * 4;
                rgba[idx + 3] = (rgba[idx + 3] as f32 * a).round() as u8;
            }
        }
    }
}

/// Cached wallpaper thumbnails rendered as Direct2D bitmaps.
pub struct ImageCache {
    entries: HashMap<String, (u64, Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap>)>,
}

impl ImageCache {
    pub fn new() -> Self {
        Self { entries: HashMap::new() }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn get(
        &mut self,
        gfx: &Gfx,
        path: &str,
        target_w: u32,
        target_h: u32,
        radius: f32,
    ) -> Option<windows::Win32::Graphics::Direct2D::ID2D1Bitmap> {
        let meta = std::fs::metadata(path).ok()?;
        // Cache thumbnails at physical pixel size so they stay pixel-sharp at
        // 125%, 150%, 200% scaling instead of being upscaled from logical px.
        let dpi = gfx.dpi_scale.max(1.0);
        let phys_w = (target_w as f32 * dpi).round().max(1.0) as u32;
        let phys_h = (target_h as f32 * dpi).round().max(1.0) as u32;
        let phys_radius = radius * dpi;
        let key = format!("{path}|{phys_w}x{phys_h}|{phys_radius:.2}");
        let stamp = meta.len().wrapping_mul(31u64.wrapping_add(meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)));
        if let Some((s, bmp)) = self.entries.get(&key) {
            if *s == stamp {
                return bmp.clone();
            }
        }
        let img = image::open(path).ok()?;
        let resized = img.resize_to_fill(phys_w, phys_h, image::imageops::FilterType::Triangle).to_rgba8();
        let (w, h) = (resized.width() as usize, resized.height() as usize);
        let mut rgba = resized.into_raw();
        round_image_rgba(&mut rgba, w, h, phys_radius);
        // premultiply for Direct2D
        let mut bgra = vec![0u8; w * h * 4];
        for i in 0..w * h {
            let r = rgba[i * 4] as f32 * rgba[i * 4 + 3] as f32 / 255.0;
            let g = rgba[i * 4 + 1] as f32 * rgba[i * 4 + 3] as f32 / 255.0;
            let b = rgba[i * 4 + 2] as f32 * rgba[i * 4 + 3] as f32 / 255.0;
            bgra[i * 4] = b.round() as u8;
            bgra[i * 4 + 1] = g.round() as u8;
            bgra[i * 4 + 2] = r.round() as u8;
            bgra[i * 4 + 3] = rgba[i * 4 + 3];
        }
        let props = windows::Win32::Graphics::Direct2D::D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: windows::Win32::Graphics::Direct2D::Common::D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let size = D2D_SIZE_U { width: w as u32, height: h as u32 };
        let bmp = unsafe {
            gfx.rt()
                .CreateBitmap(size, Some(bgra.as_ptr() as *const c_void), w as u32 * 4, &props)
                .ok()
        };
        self.entries.insert(key, (stamp, bmp.clone()));
        bmp
    }
}

pub fn draw_bitmap(gfx: &Gfx, bmp: &windows::Win32::Graphics::Direct2D::ID2D1Bitmap, dest: Rect, opacity: f32) {
    unsafe {
        gfx.rt().DrawBitmap(
            bmp,
            Some(&dest.d2d()),
            opacity,
            windows::Win32::Graphics::Direct2D::D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
            None,
        );
    }
}

/// Approximate an 8-bit alpha-blended rounded rect shadow using stacked soft fills.
pub fn soft_shadow(gfx: &Gfx, r: Rect, radius: f32, spread: f32, down: f32, alpha: f32) {
    for (i, k) in [1.0f32, 0.66, 0.33].iter().enumerate() {
        let grow = spread * (i as f32 + 1.0) / 3.0;
        let rr = Rect::new(r.x - grow, r.y - grow + down * (i as f32 + 1.0) / 3.0, r.w + grow * 2.0, r.h + grow * 2.0);
        gfx.fill_round(rr, radius + grow, Col::black(alpha * k / 3.0));
    }
}

/// Tiny inline line icons matching the original SVG set closely enough at 14-18 px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Icon {
    Displays,
    Clock,
    Profiles,
    Sliders,
    Image,
    Plus,
    Pencil,
    Trash,
    Folder,
    Power,
    Move,
    ChevronDown,
    Search,
    Check,
    Close,
    Import,
}

pub fn draw_icon(gfx: &Gfx, icon: Icon, r: Rect, color: Col, width: f32) {
    let l = r.x;
    let t = r.y;
    let w = r.w;
    let h = r.h;
    let c = color;
    match icon {
        Icon::Displays => {
            gfx.stroke_round(Rect::new(l + w * 0.10, t + h * 0.16, w * 0.80, h * 0.55), w * 0.10, c, width);
            gfx.line(l + w * 0.38, t + h * 0.83, l + w * 0.62, t + h * 0.83, c, width);
            gfx.line(l + w * 0.50, t + h * 0.71, l + w * 0.50, t + h * 0.83, c, width);
        }
        Icon::Clock => {
            gfx.stroke_circle(l + w * 0.5, t + h * 0.5, w * 0.40, c, width);
            gfx.line(l + w * 0.5, t + h * 0.5, l + w * 0.5, t + h * 0.27, c, width);
            gfx.line(l + w * 0.5, t + h * 0.5, l + w * 0.67, t + h * 0.60, c, width);
        }
        Icon::Profiles | Icon::Import => {
            gfx.stroke_round(Rect::new(l + w * 0.14, t + h * 0.18, w * 0.72, h * 0.64), w * 0.12, c, width);
            gfx.line(l + w * 0.28, t + h * 0.40, l + w * 0.72, t + h * 0.40, c, width);
            gfx.line(l + w * 0.28, t + h * 0.60, l + w * 0.56, t + h * 0.60, c, width);
        }
        Icon::Sliders => {
            for (i, y) in [0.24f32, 0.50, 0.76].iter().enumerate() {
                gfx.line(l + w * 0.14, t + h * y, l + w * 0.86, t + h * y, c, width);
                let x = match i { 0 => 0.66, 1 => 0.36, _ => 0.58 };
                gfx.fill_circle(l + w * x, t + h * y, w * 0.075, c);
            }
        }
        Icon::Image => {
            gfx.stroke_round(Rect::new(l + w * 0.12, t + h * 0.16, w * 0.76, h * 0.68), w * 0.12, c, width);
            gfx.fill_circle(l + w * 0.37, t + h * 0.38, w * 0.055, c);
            gfx.line(l + w * 0.22, t + h * 0.72, l + w * 0.44, t + h * 0.52, c, width);
            gfx.line(l + w * 0.44, t + h * 0.52, l + w * 0.78, t + h * 0.76, c, width);
        }
        Icon::Plus => {
            gfx.line(l + w * 0.5, t + h * 0.22, l + w * 0.5, t + h * 0.78, c, width);
            gfx.line(l + w * 0.22, t + h * 0.5, l + w * 0.78, t + h * 0.5, c, width);
        }
        Icon::Pencil => {
            gfx.line(l + w * 0.22, t + h * 0.78, l + w * 0.76, t + h * 0.24, c, width);
            gfx.line(l + w * 0.22, t + h * 0.78, l + w * 0.18, t + h * 0.82, c, width);
            gfx.line(l + w * 0.58, t + h * 0.26, l + w * 0.74, t + h * 0.42, c, width);
        }
        Icon::Trash => {
            gfx.line(l + w * 0.18, t + h * 0.28, l + w * 0.82, t + h * 0.28, c, width);
            gfx.line(l + w * 0.38, t + h * 0.28, l + w * 0.40, t + h * 0.18, c, width);
            gfx.line(l + w * 0.62, t + h * 0.28, l + w * 0.60, t + h * 0.18, c, width);
            gfx.line(l + w * 0.40, t + h * 0.18, l + w * 0.60, t + h * 0.18, c, width);
            gfx.line(l + w * 0.28, t + h * 0.28, l + w * 0.33, t + h * 0.82, c, width);
            gfx.line(l + w * 0.72, t + h * 0.28, l + w * 0.67, t + h * 0.82, c, width);
            gfx.line(l + w * 0.33, t + h * 0.82, l + w * 0.67, t + h * 0.82, c, width);
        }
        Icon::Folder => {
            gfx.stroke_round(Rect::new(l + w * 0.14, t + h * 0.26, w * 0.72, h * 0.54), w * 0.10, c, width);
            gfx.line(l + w * 0.20, t + h * 0.26, l + w * 0.30, t + h * 0.16, c, width);
            gfx.line(l + w * 0.30, t + h * 0.16, l + w * 0.48, t + h * 0.16, c, width);
            gfx.line(l + w * 0.48, t + h * 0.16, l + w * 0.54, t + h * 0.26, c, width);
        }
        Icon::Power => {
            gfx.stroke_circle(l + w * 0.5, t + h * 0.54, w * 0.32, c, width);
            gfx.line(l + w * 0.5, t + h * 0.16, l + w * 0.5, t + h * 0.50, c, width);
        }
        Icon::Move => {
            gfx.line(l + w * 0.5, t + h * 0.36, l + w * 0.5, t + h * 0.68, c, width);
            gfx.line(l + w * 0.36, t + h * 0.5, l + w * 0.68, t + h * 0.5, c, width);
        }
        Icon::ChevronDown => {
            gfx.line(l + w * 0.25, t + h * 0.42, l + w * 0.5, t + h * 0.64, c, width);
            gfx.line(l + w * 0.5, t + h * 0.64, l + w * 0.75, t + h * 0.42, c, width);
        }
        Icon::Search => {
            gfx.stroke_circle(l + w * 0.44, t + h * 0.44, w * 0.26, c, width);
            gfx.line(l + w * 0.63, t + h * 0.63, l + w * 0.84, t + h * 0.84, c, width);
        }
        Icon::Check => {
            gfx.line(l + w * 0.2, t + h * 0.52, l + w * 0.42, t + h * 0.74, c, width);
            gfx.line(l + w * 0.42, t + h * 0.74, l + w * 0.82, t + h * 0.28, c, width);
        }
        Icon::Close => {
            gfx.line(l + w * 0.26, t + h * 0.26, l + w * 0.74, t + h * 0.74, c, width);
            gfx.line(l + w * 0.74, t + h * 0.26, l + w * 0.26, t + h * 0.74, c, width);
        }
    }
}
