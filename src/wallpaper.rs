use crate::winutil::{take_pwstr, wide, ComGuard};
use image::imageops::FilterType;
use image::RgbImage;
use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper, DWPOS_FILL};

const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "jfif", "png", "webp", "bmp", "gif", "tif", "tiff"];
/// Formats Windows can set directly without decoding or re-encoding.
const NATIVE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "jfif", "png", "bmp", "gif", "tif", "tiff"];

fn extension_of(path: &str) -> String {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default()
}

pub fn is_image_path(path: &str) -> bool {
    IMAGE_EXTENSIONS.contains(&extension_of(path).as_str())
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

/// Normalize slashes and confirm the file exists and is an image Glasspaper can use.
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
        return Err("Use a static image: JPG, PNG, WebP, BMP, GIF, or TIFF.".to_string());
    }
    Ok(path)
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn prepared_dir() -> PathBuf {
    crate::settings::data_dir().join("prepared")
}

/// Return a wallpaper file path Windows can set directly. Direct formats in Fill
/// mode are passed through untouched. WebP and non-Fill fit modes are decoded and
/// cached as JPEG at the monitor's exact pixel size.
pub fn prepare_image(path: &str, fit: &str, width: u32, height: u32) -> Result<String, String> {
    let normalized = validate_image_path(path)?;
    let fit = crate::settings::normalize_fit(fit);
    let ext = extension_of(&normalized);
    if fit == "fill" && NATIVE_EXTENSIONS.contains(&ext.as_str()) {
        return Ok(normalized);
    }
    let w = width.clamp(16, 7680);
    let h = height.clamp(16, 4320);
    let meta = fs::metadata(&normalized).map_err(|e| format!("Could not read that image: {e}"))?;
    let stamp = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let key = format!("{normalized}|{}|{stamp}|{fit}|{w}x{h}", meta.len());
    let path = prepared_dir().join(format!("prep-{:016x}.jpg", fnv1a64(key.as_bytes())));
    if path.is_file() {
        return Ok(path.to_string_lossy().to_string());
    }
    fs::create_dir_all(prepared_dir()).map_err(|e| format!("Could not create the image cache: {e}"))?;
    render_prepared(&normalized, &fit, w, h, &path)?;
    Ok(path.to_string_lossy().to_string())
}

fn render_prepared(source: &str, fit: &str, w: u32, h: u32, dest: &Path) -> Result<(), String> {
    let decoded = image::open(source).map_err(|e| format!("Could not decode that image: {e}"))?;
    let rgb: RgbImage = match fit {
        "fit" => {
            let fitted = decoded.resize(w, h, FilterType::Lanczos3).to_rgb8();
            let mut canvas = RgbImage::from_pixel(w, h, image::Rgb([0, 0, 0]));
            let x = ((w - fitted.width()) / 2) as i64;
            let y = ((h - fitted.height()) / 2) as i64;
            image::imageops::replace(&mut canvas, &fitted, x, y);
            canvas
        }
        "center" => {
            let mut src = decoded.to_rgb8();
            let (sw, sh) = (src.width(), src.height());
            if sw >= w && sh >= h {
                image::imageops::crop(&mut src, (sw - w) / 2, (sh - h) / 2, w, h).to_image()
            } else {
                let mut canvas = RgbImage::from_pixel(w, h, image::Rgb([0, 0, 0]));
                let x = if sw >= w { -(((sw - w) / 2) as i64) } else { ((w - sw) / 2) as i64 };
                let y = if sh >= h { -(((sh - h) / 2) as i64) } else { ((h - sh) / 2) as i64 };
                image::imageops::replace(&mut canvas, &src, x, y);
                canvas
            }
        }
        "stretch" => decoded.resize_exact(w, h, FilterType::Lanczos3).to_rgb8(),
        _ => decoded.resize_to_fill(w, h, FilterType::Lanczos3).to_rgb8(),
    };
    let tmp = dest.with_extension("tmp");
    let file = fs::File::create(&tmp).map_err(|e| format!("Could not create the prepared image: {e}"))?;
    let mut writer = BufWriter::new(file);
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, 92);
    encoder
        .encode_image(&image::DynamicImage::ImageRgb8(rgb))
        .map_err(|e| format!("Could not encode the prepared image: {e}"))?;
    drop(encoder);
    drop(writer);
    if fs::rename(&tmp, dest).is_err() {
        let _ = fs::remove_file(dest);
        fs::rename(&tmp, dest).map_err(|e| format!("Could not store the prepared image: {e}"))?;
    }
    Ok(())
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
/// The image is prepared for the monitor size and fit mode first.
pub fn set_wallpaper(monitor_id: &str, path: &str, fit: &str, width: u32, height: u32) -> Result<(), String> {
    let prepared = prepare_image(path, fit, width, height)?;
    let _com = ComGuard::new();
    unsafe {
        let service = create_wallpaper_service()?;
        // The prepared image already matches the monitor, so Fill avoids extra cropping.
        let _ = service.SetPosition(DWPOS_FILL);
        let wid = wide(monitor_id);
        let wpath = wide(&prepared);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_extensions_include_webp_and_reject_scripts() {
        assert!(is_image_path(r"C:\Pictures\photo.WEBP"));
        assert!(is_image_path("photo.jpeg"));
        assert!(!is_image_path("photo.svg"));
        assert!(!is_image_path("photo.exe"));
        assert!(!is_image_path(""));
        assert_eq!(extension_of(r"C:\a\b.PNG"), "png");
    }

    #[test]
    fn webp_is_not_in_the_direct_windows_list() {
        assert!(!NATIVE_EXTENSIONS.contains(&"webp"));
        assert!(IMAGE_EXTENSIONS.contains(&"webp"));
    }

    #[test]
    fn missing_image_is_reported_as_not_found() {
        let err = validate_image_path(r"C:\definitely-not-here-glasspaper\missing.png").unwrap_err();
        assert!(err.contains("File not found") || err.contains("could not be found"));
    }

    #[test]
    fn fill_passes_native_images_through_and_other_fits_render_monitor_sized_jpeg() {
        let dir = std::env::temp_dir().join("glasspaper-wallpaper-tests");
        let _ = fs::create_dir_all(&dir);
        let src = dir.join(format!("source-{}.png", std::process::id()));
        let img = image::RgbImage::from_fn(100, 50, |x, _| image::Rgb([(x * 2) as u8, 40, 200]));
        img.save(&src).unwrap();
        let src_str = src.to_string_lossy().to_string();

        assert_eq!(prepare_image(&src_str, "fill", 64, 64).unwrap(), src_str);
        for fit in ["fit", "center", "stretch"] {
            let out = prepare_image(&src_str, fit, 64, 64).unwrap();
            assert!(out.ends_with(".jpg"), "{fit} should use a prepared JPEG");
            let bytes = fs::read(&out).unwrap();
            assert_eq!(&bytes[..2], &[0xFF, 0xD8], "JPEG header for {fit}");
            let decoded = image::load_from_memory(&bytes).unwrap();
            assert_eq!((decoded.width(), decoded.height()), (64, 64));
            // Same source, fit and size must hit the same cache entry.
            assert_eq!(prepare_image(&src_str, fit, 64, 64).unwrap(), out);
        }
        let _ = fs::remove_file(&src);
    }
}
