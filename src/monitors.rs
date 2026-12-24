use crate::winutil::{take_pwstr, wide, ComGuard};
use serde::Serialize;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    /// Stable id used in settings. This is the Windows wallpaper service monitor
    /// path when available, otherwise the GDI device name.
    pub id: String,
    pub label: String,
    pub device_name: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
    pub dpi: u32,
}

#[derive(Clone, Debug)]
pub struct ComMonitor {
    pub id: String,
    pub rect: RECT,
}

struct RawMonitor {
    device_name: String,
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    is_primary: bool,
    dpi: u32,
}

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _clip: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let out = &mut *(lparam.0 as *mut Vec<RawMonitor>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    let ok = GetMonitorInfoW(
        hmonitor,
        &mut info.monitorInfo as *mut MONITORINFO as *mut _,
    );
    if !ok.as_bool() {
        return BOOL(1);
    }
    let end = info
        .szDevice
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(info.szDevice.len());
    let device_name = String::from_utf16_lossy(&info.szDevice[..end]);
    let mut dpi_x = 96u32;
    let mut dpi_y = 96u32;
    let _ = GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
    let r = info.monitorInfo.rcMonitor;
    out.push(RawMonitor {
        device_name,
        left: r.left,
        top: r.top,
        width: r.right - r.left,
        height: r.bottom - r.top,
        is_primary: (info.monitorInfo.dwFlags & 1) != 0, // MONITORINFOF_PRIMARY
        dpi: if dpi_x == 0 { 96 } else { dpi_x },
    });
    BOOL(1)
}

/// Enumerate active monitors with GDI, including physical pixel bounds and DPI.
fn list_raw_monitors() -> Vec<RawMonitor> {
    let mut raw: Vec<RawMonitor> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitor_proc),
            LPARAM(&mut raw as *mut Vec<RawMonitor> as isize),
        );
    }
    raw.sort_by_key(|m| (m.left, m.top, m.device_name.clone()));
    raw
}

/// Ask the Windows wallpaper COM service for its monitor paths and rectangles.
/// On newer Windows builds this is an out-of-process server, so CLSCTX_ALL is required.
pub fn list_com_monitors() -> Result<Vec<ComMonitor>, String> {
    let _com = ComGuard::new();
    unsafe {
        let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)
            .map_err(|e| format!("Windows wallpaper service unavailable: {e}"))?;
        let count = dw
            .GetMonitorDevicePathCount()
            .map_err(|e| format!("GetMonitorDevicePathCount failed: {e}"))?;
        let mut out = Vec::new();
        for i in 0..count {
            let pw = match dw.GetMonitorDevicePathAt(i) {
                Ok(p) => p,
                Err(_) => continue,
            };
            let id = take_pwstr(pw);
            if id.is_empty() {
                continue;
            }
            let wid = wide(&id);
            if let Ok(rect) = dw.GetMonitorRECT(PCWSTR(wid.as_ptr())) {
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                if w > 0 && h > 0 {
                    out.push(ComMonitor { id, rect });
                }
            }
        }
        Ok(out)
    }
}

fn raw_from_com_id(id: &str) -> Option<String> {
    // Example: \\?\DISPLAY#MSI3DB6#5&99fda91&0&UID4357#{...}
    let upper = id.to_ascii_uppercase();
    let marker = "DISPLAY#";
    let start = upper.find(marker)? + marker.len();
    let rest = &id[start..];
    let code = rest.split('#').next()?;
    if code.len() < 3 {
        return None;
    }
    Some(code[..3].to_ascii_uppercase())
}

fn vendor_label(code: &str) -> Option<&'static str> {
    Some(match code {
        "MSI" => "MSI",
        "XMI" => "Xiaomi",
        "DEL" => "Dell",
        "SAM" => "Samsung",
        "GSM" => "LG",
        "LEN" => "Lenovo",
        "AUS" => "ASUS",
        "AOC" => "AOC",
        "ACR" => "Acer",
        "BNQ" => "BenQ",
        "HWP" => "HP",
        "HPN" => "HP",
        "PHL" => "Philips",
        "VSC" => "ViewSonic",
        "GBT" => "Gigabyte",
        "IVM" => "iiyama",
        "SNY" => "Sony",
        "PAN" => "Panasonic",
        "ELE" => "Element",
        "VIZ" => "Vizio",
        _ => return None,
    })
}

/// List active monitors, attaching the matching Windows wallpaper COM monitor id.
pub fn list_monitors() -> Vec<MonitorInfo> {
    let raw = list_raw_monitors();
    let com = list_com_monitors().unwrap_or_else(|err| {
        eprintln!("Glasspaper: {err}");
        Vec::new()
    });
    let mut out: Vec<MonitorInfo> = Vec::new();
    for m in raw {
        let matched = com.iter().find(|c| {
            c.rect.left == m.left
                && c.rect.top == m.top
                && (c.rect.right - c.rect.left) == m.width
                && (c.rect.bottom - c.rect.top) == m.height
        });
        let id = matched
            .map(|c| c.id.clone())
            .unwrap_or_else(|| m.device_name.clone());
        let code = matched.and_then(|c| raw_from_com_id(&c.id));
        let mut label = code
            .as_deref()
            .and_then(vendor_label)
            .unwrap_or("Display")
            .to_string();
        // Make labels unique if the same vendor has several screens.
        let base = label.clone();
        let mut suffix = 2;
        while out.iter().any(|o| o.label == label) {
            label = format!("{base} {suffix}");
            suffix += 1;
        }
        out.push(MonitorInfo {
            id,
            label,
            device_name: m.device_name,
            left: m.left,
            top: m.top,
            width: m.width,
            height: m.height,
            is_primary: m.is_primary,
            dpi: m.dpi,
        });
    }
    out
}

/// Stable description of the current monitor layout, used to ignore unrelated
/// WM_DEVICECHANGE bursts while still reacting to real display hot-plug events.
pub fn layout_signature(monitors: &[MonitorInfo]) -> String {
    let mut parts: Vec<String> = monitors
        .iter()
        .map(|m| format!("{}:{}:{}:{}:{}:{}:{}", m.id, m.left, m.top, m.width, m.height, m.dpi, m.is_primary))
        .collect();
    parts.sort();
    parts.join("|")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(id: &str, left: i32, width: i32) -> MonitorInfo {
        MonitorInfo {
            id: id.into(),
            label: id.into(),
            device_name: id.into(),
            left,
            top: 0,
            width,
            height: 1080,
            is_primary: left == 0,
            dpi: 96,
        }
    }

    #[test]
    fn layout_signature_changes_only_when_geometry_changes() {
        let base = vec![monitor("a", 0, 1920), monitor("b", 1920, 2560)];
        let mut reordered = base.clone();
        reordered.reverse();
        assert_eq!(layout_signature(&base), layout_signature(&reordered));

        let mut moved = base.clone();
        moved[1].left = 2560;
        assert_ne!(layout_signature(&base), layout_signature(&moved));

        let mut resized = base.clone();
        resized[0].width = 1280;
        assert_ne!(layout_signature(&base), layout_signature(&resized));
    }
}
