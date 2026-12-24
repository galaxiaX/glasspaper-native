use crate::monitors::MonitorInfo;
use crate::settings::DisplaySettings;
use crate::wallpaper;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub struct ImportOutcome {
    pub displays: BTreeMap<String, DisplaySettings>,
    pub wallpapers: usize,
    pub clocks: usize,
}

fn wallpaper_engine_config_path() -> PathBuf {
    if let Some(custom) = std::env::var_os("GLASSPAPER_WE_CONFIG") {
        return PathBuf::from(custom);
    }
    let candidates = [
        r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\config.json",
        r"C:\Program Files\Steam\steamapps\common\wallpaper_engine\config.json",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.is_file() {
            return p;
        }
    }
    PathBuf::from(candidates[0])
}

/// Read Wallpaper Engine's JSON config strictly read-only and copy only the
/// selected wallpapers. Images become static wallpapers; web wallpapers
/// (HTML files) become the native Glasspaper clock on that same display.
///
/// Monitor0 / Monitor1 in Wallpaper Engine are matched to physical displays
/// ordered left-to-right, which matches how Wallpaper Engine numbers screens.
fn find_selected_wallpapers(value: &Value, depth: u32) -> Option<&serde_json::Map<String, Value>> {
    if depth > 5 {
        return None;
    }
    let map = value.as_object()?;
    if let Some(selected) = map
        .get("wallpaperconfig")
        .and_then(|wc| wc.get("selectedwallpapers"))
        .and_then(|s| s.as_object())
    {
        return Some(selected);
    }
    for (key, child) in map {
        // Only follow the live profile objects, never the recent-history list
        // that contains old setups the user may have already moved away from.
        if key == "wallpaperconfigrecent" || key == "browser" || key == "editor" {
            continue;
        }
        if let Some(found) = find_selected_wallpapers(child, depth + 1) {
            return Some(found);
        }
    }
    None
}

pub fn import_from_wallpaper_engine(monitors: &[MonitorInfo]) -> Option<ImportOutcome> {
    let raw = fs::read_to_string(wallpaper_engine_config_path()).ok()?;
    let config: Value = serde_json::from_str(&raw).ok()?;
    // Wallpaper Engine nests it as <user>.general.wallpaperconfig on current
    // builds, while older builds put wallpaperconfig directly under <user>.
    let selected = find_selected_wallpapers(&config, 0)?;
    let mut displays: BTreeMap<String, DisplaySettings> = BTreeMap::new();
    let mut wallpapers = 0usize;
    let mut clocks = 0usize;

    for (index, monitor) in monitors.iter().enumerate() {
        let key = format!("Monitor{index}");
        let Some(file) = selected
            .get(&key)
            .and_then(|v| v.get("file"))
            .and_then(|v| v.as_str())
        else {
            continue;
        };
        let normalized = file.trim().trim_matches('"').replace('/', "\\");
        if wallpaper::is_image_path(&normalized) {
            if let Ok(path) = wallpaper::validate_image_path(&normalized) {
                displays.insert(
                    monitor.id.clone(),
                    DisplaySettings {
                        wallpaper: Some(path),
                        backdrop: None,
                        clock_enabled: false,
                        fit: "fill".to_string(),
                    },
                );
                wallpapers += 1;
            }
        } else if normalized.to_ascii_lowercase().ends_with(".html")
            || normalized.to_ascii_lowercase().ends_with(".htm")
        {
            displays.insert(
                monitor.id.clone(),
                DisplaySettings {
                    wallpaper: None,
                    backdrop: None,
                    clock_enabled: true,
                    fit: "fill".to_string(),
                },
            );
            clocks += 1;
        }
    }

    if displays.is_empty() {
        None
    } else {
        Some(ImportOutcome {
            displays,
            wallpapers,
            clocks,
        })
    }
}

/// Fallback for a machine without Wallpaper Engine: keep whatever static
/// wallpapers Windows already has per monitor.
pub fn seed_from_current_wallpapers(monitors: &[MonitorInfo]) -> BTreeMap<String, DisplaySettings> {
    let mut displays = BTreeMap::new();
    for monitor in monitors {
        if let Ok(Some(current)) = wallpaper::get_wallpaper(&monitor.id) {
            if let Ok(path) = wallpaper::validate_image_path(&current) {
                displays.insert(
                    monitor.id.clone(),
                    DisplaySettings {
                        wallpaper: Some(path),
                        backdrop: None,
                        clock_enabled: false,
                        fit: "fill".to_string(),
                    },
                );
            }
        }
    }
    displays
}
