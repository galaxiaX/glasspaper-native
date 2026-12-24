use crate::winutil::{take_pwstr, wide, ComGuard};
use std::path::Path;
use windows::core::PCWSTR;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper, DWPOS_FILL};

const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "jfif", "png", "bmp", "gif", "tif", "tiff"];

pub fn is_image_path(path: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn strip_extended_prefix(path: &str) -> String {
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    if let Some(rest) = path.strip_prefix(r"\\?\") {
        return rest.to_string();
    }
    path.to_string()
}

/// Normalize slashes and confirm the file exists and is an image Windows can use.
pub fn validate_image_path(input: &str) -> Result<String, String> {
    let cleaned = input.trim().trim_matches('"').replace('/', "\\");
    let mut path = cleaned;
    if !Path::new(&path).is_absolute() {
        let abs = std::fs::canonicalize(&path)
            .map_err(|_| "That file could not be found.".to_string())?;
        path = strip_extended_prefix(&abs.to_string_lossy());
    }
    let p = Path::new(&path);
    if !p.is_file() {
        return Err(format!("File not found: {path}"));
    }
    if !is_image_path(&path) {
        return Err("Use a static image: JPG, PNG, BMP, GIF, or TIFF.".to_string());
    }
    Ok(path)
}

fn create_wallpaper_service() -> Result<IDesktopWallpaper, String> {
    unsafe {
        CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).map_err(|e| {
            format!(
                "Could not open the Windows wallpaper service. \
                 Use CLSCTX_ALL on Windows 11 (error {e})."
            )
        })
    }
}

/// Assign a static image to one monitor using IDesktopWallpaper::SetWallpaper.
pub fn set_wallpaper(monitor_id: &str, path: &str) -> Result<(), String> {
    let normalized = validate_image_path(path)?;
    let _com = ComGuard::new();
    unsafe {
        let service = create_wallpaper_service()?;
        // Wallpaper position is a per-session setting on Windows; Fill looks best on
        // mixed ultrawide / 16:9 setups and keeps every photo edge-to-edge.
        let _ = service.SetPosition(DWPOS_FILL);
        let wid = wide(monitor_id);
        let wpath = wide(&normalized);
        service
            .SetWallpaper(PCWSTR(wid.as_ptr()), PCWSTR(wpath.as_ptr()))
            .map_err(|e| format!("Windows refused the wallpaper for this display: {e}"))?;
    }
    Ok(())
}

/// Read the wallpaper Windows currently has for a monitor path.
pub fn get_wallpaper(monitor_id: &str) -> Result<Option<String>, String> {
    let _com = ComGuard::new();
    unsafe {
        let service = create_wallpaper_service()?;
        let wid = wide(monitor_id);
        let pw = service
            .GetWallpaper(PCWSTR(wid.as_ptr()))
            .map_err(|e| format!("GetWallpaper failed: {e}"))?;
        let s = take_pwstr(pw);
        if s.trim().is_empty() {
            Ok(None)
        } else {
            Ok(Some(s))
        }
    }
}
