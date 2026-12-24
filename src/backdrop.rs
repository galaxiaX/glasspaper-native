use crate::monitors::MonitorInfo;
use crate::settings::{data_dir, Backdrop, DisplaySettings, Settings};
use std::collections::HashSet;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

/// Generated colour/gradient wallpapers live here, content-addressed by
/// colours, angle and pixel size so the same look is rendered only once.
pub fn cache_dir() -> PathBuf {
    data_dir().join("generated")
}

fn parse_rgb(hex: &str) -> [f32; 3] {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return [15.0, 32.0, 39.0];
    }
    let channel = |range: std::ops::Range<usize>| -> f32 {
        u8::from_str_radix(&h[range], 16)
            .map(|v| v as f32)
            .unwrap_or(0.0)
    };
    [channel(0..2), channel(2..4), channel(4..6)]
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn canonical_key(b: &Backdrop, width: u32, height: u32) -> String {
    if b.kind == "solid" {
        format!("solid:{}:{}x{}", b.primary(), width, height)
    } else {
        format!(
            "gradient:{}:{}:{:.1}:{}x{}",
            b.primary(),
            b.secondary(),
            b.angle,
            width,
            height
        )
    }
}

/// Deterministic cache file name for a backdrop at a given pixel size.
pub fn bmp_filename(b: &Backdrop, width: u32, height: u32) -> String {
    let mut clean = b.clone();
    clean.normalize();
    let w = width.clamp(64, 7680);
    let h = height.clamp(64, 4320);
    let key = canonical_key(&clean, w, h);
    format!("bg-{:016x}.bmp", fnv1a64(key.as_bytes()))
}

/// Return a 24-bit BMP path for this backdrop and monitor size, rendering it
/// on first use. Windows draws the returned bitmap natively as the wallpaper.
pub fn ensure_bmp(backdrop: &Backdrop, width: u32, height: u32) -> Result<String, String> {
    let mut clean = backdrop.clone();
    clean.normalize();
    let w = width.clamp(64, 7680);
    let h = height.clamp(64, 4320);
    let dir = cache_dir();
    let path = dir.join(bmp_filename(&clean, w, h));
    if path.is_file() {
        return Ok(path.to_string_lossy().to_string());
    }
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create the background cache: {e}"))?;
    render_bmp(&clean, w, h, &path)?;
    Ok(path.to_string_lossy().to_string())
}

fn render_bmp(backdrop: &Backdrop, width: u32, height: u32, path: &Path) -> Result<(), String> {
    let w = width as usize;
    let h = height as usize;
    let wf = width as f32;
    let hf = height as f32;
    let row_size = (w * 3 + 3) & !3usize;
    let pixel_size = row_size
        .checked_mul(h)
        .ok_or_else(|| "Background is too large to render.".to_string())?;
    let file_size = 54usize
        .checked_add(pixel_size)
        .ok_or_else(|| "Background is too large to render.".to_string())?;
    if file_size > u32::MAX as usize {
        return Err("Background is too large for a bitmap file.".to_string());
    }

    let tmp = path.with_extension("tmp");
    let file = fs::File::create(&tmp)
        .map_err(|e| format!("Could not create the background bitmap: {e}"))?;
    let mut writer = BufWriter::with_capacity(1 << 16, file);

    // BITMAPFILEHEADER (14 bytes) + BITMAPINFOHEADER (40 bytes), 24-bit BGR.
    let mut header = [0u8; 54];
    header[0] = b'B';
    header[1] = b'M';
    header[2..6].copy_from_slice(&(file_size as u32).to_le_bytes());
    header[10..14].copy_from_slice(&54u32.to_le_bytes());
    header[14..18].copy_from_slice(&40u32.to_le_bytes());
    header[18..22].copy_from_slice(&(width as i32).to_le_bytes());
    header[22..26].copy_from_slice(&(height as i32).to_le_bytes());
    header[26..28].copy_from_slice(&1u16.to_le_bytes());
    header[28..30].copy_from_slice(&24u16.to_le_bytes());
    header[34..38].copy_from_slice(&(pixel_size as u32).to_le_bytes());
    header[38..42].copy_from_slice(&2835i32.to_le_bytes());
    header[42..46].copy_from_slice(&2835i32.to_le_bytes());
    let write_err = |e: std::io::Error| format!("Could not write the background bitmap: {e}");
    writer.write_all(&header).map_err(write_err)?;

    let c1 = parse_rgb(backdrop.primary());
    let c2 = parse_rgb(backdrop.secondary());
    let gradient = backdrop.kind == "gradient";

    // Same geometry as CSS linear-gradient(angle, c1, c2):
    // 0deg points up, 90deg points right, and the four corners span 0..1.
    let rad = backdrop.angle.to_radians();
    let (sin_a, cos_a) = rad.sin_cos();
    let dx = sin_a;
    let dy = -cos_a;
    let length = ((wf * dx).abs() + (hf * dy).abs()).max(1e-3);
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    let slope = dx / length;

    let mut row = vec![0u8; row_size];
    for file_row in 0..h {
        // BMP rows are stored bottom-up.
        let y = (h - 1 - file_row) as f32 + 0.5;
        let base = 0.5 + (y - cy) * dy / length;
        for x in 0..w {
            let t = if gradient {
                (base + (x as f32 + 0.5 - cx) * slope).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let r = (c1[0] + (c2[0] - c1[0]) * t + 0.5).clamp(0.0, 255.0) as u8;
            let g = (c1[1] + (c2[1] - c1[1]) * t + 0.5).clamp(0.0, 255.0) as u8;
            let b = (c1[2] + (c2[2] - c1[2]) * t + 0.5).clamp(0.0, 255.0) as u8;
            let px = &mut row[x * 3..x * 3 + 3];
            px[0] = b;
            px[1] = g;
            px[2] = r;
        }
        writer.write_all(&row).map_err(write_err)?;
    }
    writer.flush().map_err(write_err)?;
    drop(writer);

    if fs::rename(&tmp, path).is_err() {
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path)
            .map_err(|e| format!("Could not store the background bitmap: {e}"))?;
    }
    Ok(())
}

/// Delete cached bitmaps that neither the current setup nor any saved profile
/// refers to at the current monitor sizes. The active wallpaper files are
/// always part of the current setup, so they are never removed.
pub fn prune_unused(settings: &Settings, monitors: &[MonitorInfo]) {
    let sizes: Vec<(u32, u32)> = monitors
        .iter()
        .map(|m| (m.width.max(1) as u32, m.height.max(1) as u32))
        .collect();
    if sizes.is_empty() {
        return;
    }
    let mut keep: HashSet<String> = HashSet::new();
    let mut add_display = |display: &DisplaySettings| {
        if let Some(backdrop) = display.backdrop.as_ref() {
            for (w, h) in &sizes {
                keep.insert(bmp_filename(backdrop, *w, *h));
            }
        }
    };
    for display in settings.displays.values() {
        add_display(display);
    }
    for profile in &settings.profiles {
        for display in profile.displays.values() {
            add_display(display);
        }
    }
    let Ok(entries) = fs::read_dir(cache_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("bg-") && name.ends_with(".bmp") && !keep.contains(&name) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join("glasspaper-backdrop-tests");
        let _ = fs::create_dir_all(&dir);
        dir.join(format!("{tag}-{}.bmp", std::process::id()))
    }

    #[test]
    fn horizontal_gradient_runs_left_to_right() {
        let mut b = Backdrop {
            kind: "gradient".to_string(),
            colors: vec!["#000000".to_string(), "#FFFFFF".to_string()],
            angle: 90.0,
        };
        b.normalize();
        let path = temp_path("horizontal");
        render_bmp(&b, 64, 64, &path).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(&bytes[0..2], b"BM");
        assert_eq!(u32::from_le_bytes(bytes[18..22].try_into().unwrap()), 64);
        assert_eq!(u32::from_le_bytes(bytes[22..26].try_into().unwrap()), 64);
        assert_eq!(bytes.len(), 54 + 64 * 64 * 3);
        // Rows are stored bottom-up; any row works for a horizontal gradient.
        let row = &bytes[54..54 + 64 * 3];
        assert!(row[0] < 12, "left edge should be near the start colour");
        let right = &row[63 * 3..63 * 3 + 3];
        assert!(
            right.iter().all(|&v| v > 243),
            "right edge should be near the end colour"
        );
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn vertical_gradient_runs_bottom_to_top_like_css_0deg() {
        let mut b = Backdrop {
            kind: "gradient".to_string(),
            colors: vec!["#000000".to_string(), "#FFFFFF".to_string()],
            angle: 0.0,
        };
        b.normalize();
        let path = temp_path("vertical");
        render_bmp(&b, 64, 64, &path).unwrap();
        let bytes = fs::read(&path).unwrap();
        let row_size = 64 * 3;
        // First stored row is the bottom row: CSS 0deg starts at the bottom.
        let bottom = &bytes[54..54 + 3];
        let top_start = 54 + row_size * 63;
        let top = &bytes[top_start..top_start + 3];
        assert!(
            bottom.iter().all(|&v| v < 12),
            "bottom should be the start colour"
        );
        assert!(top.iter().all(|&v| v > 243), "top should be the end colour");
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn solid_backdrop_fills_every_pixel() {
        let mut b = Backdrop {
            kind: "solid".to_string(),
            colors: vec!["#112233".to_string()],
            angle: 0.0,
        };
        b.normalize();
        let path = temp_path("solid");
        render_bmp(&b, 64, 48, &path).unwrap();
        let bytes = fs::read(&path).unwrap();
        let row_size = 64 * 3;
        for y in 0..48 {
            for x in 0..64 {
                let px = &bytes[54 + y * row_size + x * 3..54 + y * row_size + x * 3 + 3];
                assert_eq!(px, &[0x33, 0x22, 0x11]);
            }
        }
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn cache_name_is_stable_and_size_specific() {
        let b = Backdrop::default();
        assert_eq!(bmp_filename(&b, 2560, 1440), bmp_filename(&b, 2560, 1440));
        assert_ne!(bmp_filename(&b, 2560, 1440), bmp_filename(&b, 3440, 1440));
        let mut c = b.clone();
        c.angle = 10.0;
        assert_ne!(bmp_filename(&b, 2560, 1440), bmp_filename(&c, 2560, 1440));
    }
}
