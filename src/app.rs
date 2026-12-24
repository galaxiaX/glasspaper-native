use crate::backdrop::{ensure_bmp, prune_unused};
use crate::clock::{OverlayManager, OverlaySpec};
use crate::fonts;
use crate::migration;
use crate::monitors::{self, MonitorInfo};
use crate::settings::{self, Backdrop, ClockSettings, DisplaySettings, Profile, Settings};
use crate::startup;
use crate::wallpaper;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

pub struct App {
    pub settings: Settings,
    pub monitors: Vec<MonitorInfo>,
    pub overlays: OverlayManager,
    pub fonts: Vec<String>,
    pub data_dir: String,
    pub settings_path: String,
    pub launch_enabled: bool,
}

impl App {
    pub fn load() -> (Self, Vec<String>) {
        let mut startup_problems = Vec::new();
        let existed = settings::settings_path().exists();
        let mut loaded = if existed {
            settings::load()
        } else {
            let mut fresh = Settings::default();
            // Seed the native clone from the original Glasspaper settings when they exist,
            // otherwise do the same first-run read-only Wallpaper Engine import.
            let original = std::env::var_os("APPDATA")
                .map(|p| std::path::PathBuf::from(p).join("Glasspaper").join("settings.json"));
            if let Some(orig) = original.filter(|p| p.is_file()) {
                match std::fs::read_to_string(&orig)
                    .ok()
                    .and_then(|raw| serde_json::from_str::<Settings>(&raw).ok())
                {
                    Some(s) => fresh = s,
                    None => startup_problems.push("Could not read original Glasspaper settings; using defaults.".into()),
                }
            } else {
                let detected = monitors::list_monitors();
                if let Some(outcome) = migration::import_from_wallpaper_engine(&detected) {
                    fresh.displays = outcome.displays;
                } else {
                    fresh.displays = migration::seed_from_current_wallpapers(&detected);
                }
                fresh.clock.normalize();
                fresh.profiles.push(Profile {
                    id: "everyday".to_string(),
                    name: "Everyday".to_string(),
                    displays: fresh.displays.clone(),
                    clock: fresh.clock.clone(),
                });
                fresh.active_profile = Some("everyday".to_string());
            }
            fresh.clock.normalize();
            fresh.launch_at_startup = startup::is_enabled();
            if let Err(err) = settings::save(&fresh) {
                startup_problems.push(format!("Could not save settings: {err}"));
            }
            fresh
        };
        loaded.clock.normalize();
        if loaded.launch_at_startup && startup::is_enabled() {
            let _ = startup::set_enabled(true);
        }
        let detected = monitors::list_monitors();
        let font_list = fonts::list_font_families().unwrap_or_else(|_| vec!["Segoe UI".into(), "Arial".into()]);
        let app = Self {
            settings: loaded,
            monitors: detected,
            overlays: OverlayManager::new(),
            fonts: font_list,
            data_dir: settings::data_dir().to_string_lossy().to_string(),
            settings_path: settings::settings_path().to_string_lossy().to_string(),
            launch_enabled: startup::is_enabled(),
        };
        (app, startup_problems)
    }

    pub fn display(&self, id: &str) -> DisplaySettings {
        self.settings.displays.get(id).cloned().unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        settings::save(&self.settings)
    }

    pub fn sync_overlays(&self) {
        let specs: Vec<OverlaySpec> = self
            .monitors
            .iter()
            .filter(|m| self.settings.displays.get(&m.id).map(|d| d.clock_enabled).unwrap_or(false))
            .map(|m| OverlaySpec {
                label: m.label.clone(),
                left: m.left,
                top: m.top,
                width: m.width,
                height: m.height,
                dpi: m.dpi,
                clock: self.settings.clock.clone(),
            })
            .collect();
        self.overlays.apply(specs);
    }

    pub fn apply_wallpapers(&self) -> Vec<String> {
        let mut problems = Vec::new();
        for m in &self.monitors {
            let Some(display) = self.settings.displays.get(&m.id) else { continue };
            let path = if let Some(backdrop) = display.backdrop.as_ref() {
                match ensure_bmp(backdrop, m.width.max(1) as u32, m.height.max(1) as u32) {
                    Ok(path) => path,
                    Err(err) => {
                        problems.push(format!("{}: {err}", m.label));
                        continue;
                    }
                }
            } else if let Some(path) = display.wallpaper.as_ref() {
                if !Path::new(path).is_file() {
                    problems.push(format!("{}: image file is missing ({path})", m.label));
                    continue;
                }
                path.clone()
            } else {
                continue;
            };
            if let Err(err) = wallpaper::set_wallpaper(&m.id, &path) {
                problems.push(format!("{}: {err}", m.label));
            }
        }
        prune_unused(&self.settings, &self.monitors);
        problems
    }

    pub fn apply_all(&mut self) -> Vec<String> {
        self.monitors = monitors::list_monitors();
        let mut problems = self.apply_wallpapers();
        if self.monitors.is_empty() {
            problems.push("No active displays were found.".into());
        }
        self.sync_overlays();
        problems
    }

    pub fn set_wallpaper(&mut self, monitor_id: &str, path: &str) -> Result<(), String> {
        let normalized = wallpaper::validate_image_path(path)?;
        wallpaper::set_wallpaper(monitor_id, &normalized)?;
        let entry = self.settings.displays.entry(monitor_id.to_string()).or_default();
        entry.wallpaper = Some(normalized);
        entry.backdrop = None;
        self.save()?;
        prune_unused(&self.settings, &self.monitors);
        Ok(())
    }

    pub fn clear_wallpaper(&mut self, monitor_id: &str) -> Result<(), String> {
        let entry = self.settings.displays.entry(monitor_id.to_string()).or_default();
        entry.wallpaper = None;
        entry.backdrop = None;
        self.save()?;
        prune_unused(&self.settings, &self.monitors);
        Ok(())
    }

    pub fn set_backdrop(&mut self, monitor_id: &str, mut backdrop: Backdrop) -> Result<(), String> {
        backdrop.normalize();
        let monitor = self
            .monitors
            .iter()
            .find(|m| m.id == monitor_id)
            .cloned()
            .ok_or_else(|| "That display is not connected right now.".to_string())?;
        let bitmap = ensure_bmp(&backdrop, monitor.width.max(1) as u32, monitor.height.max(1) as u32)?;
        wallpaper::set_wallpaper(monitor_id, &bitmap)?;
        let entry = self.settings.displays.entry(monitor_id.to_string()).or_default();
        entry.wallpaper = None;
        entry.backdrop = Some(backdrop);
        self.save()?;
        prune_unused(&self.settings, &self.monitors);
        Ok(())
    }

    pub fn set_clock_enabled(&mut self, monitor_id: &str, enabled: bool) -> Result<(), String> {
        self.settings.displays.entry(monitor_id.to_string()).or_default().clock_enabled = enabled;
        self.save()?;
        self.sync_overlays();
        Ok(())
    }

    pub fn update_clock(&mut self, mut clock: ClockSettings) -> Result<(), String> {
        clock.normalize();
        self.settings.clock = clock;
        self.save()?;
        self.sync_overlays();
        Ok(())
    }

    pub fn set_launch_at_startup(&mut self, enabled: bool) -> Result<(), String> {
        startup::set_enabled(enabled)?;
        self.launch_enabled = enabled;
        self.settings.launch_at_startup = enabled;
        self.save()
    }

    fn current_display_entries(&self) -> BTreeMap<String, DisplaySettings> {
        let ids: HashSet<String> = self.monitors.iter().map(|m| m.id.clone()).collect();
        self.settings
            .displays
            .iter()
            .filter(|(id, _)| ids.contains(*id))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    pub fn save_profile(&mut self, name: &str) -> Result<Profile, String> {
        let clean_name = if name.trim().is_empty() {
            "Untitled setup".to_string()
        } else {
            name.trim().chars().take(60).collect()
        };
        let profile = Profile {
            id: settings::new_profile_id(),
            name: clean_name,
            displays: self.current_display_entries(),
            clock: self.settings.clock.clone(),
        };
        self.settings.profiles.push(profile.clone());
        self.settings.active_profile = Some(profile.id.clone());
        self.save()?;
        Ok(profile)
    }

    pub fn update_profile(&mut self, id: &str) -> Result<(), String> {
        let displays = self.current_display_entries();
        let clock = self.settings.clock.clone();
        let Some(profile) = self.settings.profiles.iter_mut().find(|p| p.id == id) else {
            return Err("That profile no longer exists.".into());
        };
        profile.displays = displays;
        profile.clock = clock;
        self.settings.active_profile = Some(id.to_string());
        self.save()
    }

    pub fn rename_profile(&mut self, id: &str, name: &str) -> Result<(), String> {
        let clean: String = name.trim().chars().take(60).collect();
        if clean.is_empty() {
            return Err("Profile name cannot be empty.".into());
        }
        let Some(profile) = self.settings.profiles.iter_mut().find(|p| p.id == id) else {
            return Err("That profile no longer exists.".into());
        };
        profile.name = clean;
        self.save()
    }

    pub fn delete_profile(&mut self, id: &str) -> Result<(), String> {
        self.settings.profiles.retain(|p| p.id != id);
        if self.settings.active_profile.as_deref() == Some(id) {
            self.settings.active_profile = None;
        }
        self.save()?;
        prune_unused(&self.settings, &self.monitors);
        Ok(())
    }

    pub fn apply_profile(&mut self, id: &str) -> Result<String, String> {
        let Some(profile) = self.settings.profiles.iter().find(|p| p.id == id).cloned() else {
            return Err("That profile no longer exists.".into());
        };
        self.settings.displays = profile.displays;
        self.settings.clock = profile.clock;
        self.settings.clock.normalize();
        self.settings.active_profile = Some(profile.id);
        self.save()?;
        let problems = self.apply_all();
        if problems.is_empty() {
            Ok("Profile applied.".into())
        } else {
            Ok(format!("Profile applied with {} warning(s): {}", problems.len(), problems.join(" ")))
        }
    }

    pub fn import_wallpaper_engine(&mut self) -> Result<String, String> {
        let fresh = monitors::list_monitors();
        let outcome = migration::import_from_wallpaper_engine(&fresh)
            .ok_or_else(|| "No Wallpaper Engine setup was found to import.".to_string())?;
        self.monitors = fresh;
        self.settings.displays = outcome.displays.clone();
        self.save()?;
        let problems = self.apply_all();
        let mut message = format!(
            "Imported {} image wallpaper{} and {} clock display{} from Wallpaper Engine.",
            outcome.wallpapers,
            if outcome.wallpapers == 1 { "" } else { "s" },
            outcome.clocks,
            if outcome.clocks == 1 { "" } else { "s" }
        );
        if !problems.is_empty() {
            message.push_str(&format!(" Warnings: {}", problems.join(" ")));
        }
        Ok(message)
    }

    pub fn open_data_folder(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.data_dir).map_err(|e| e.to_string())?;
        std::process::Command::new("explorer.exe")
            .arg(&self.data_dir)
            .spawn()
            .map_err(|e| format!("Could not open Explorer: {e}"))?;
        Ok(())
    }

    pub fn log(&self, message: &str) {
        let _ = settings::append_ui_log(message);
    }
}
