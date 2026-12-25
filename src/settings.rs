use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const SETTINGS_VERSION: u32 = 1;

/// Clock layout templates, in the order shown in the settings gallery.
pub const CLOCK_TEMPLATES: [&str; 8] = [
    "flip", "classic", "card", "tiles", "split", "poster", "bar", "outline",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ClockSettings {
    #[serde(rename = "use24h")]
    pub use_24h: bool,
    pub show_seconds: bool,
    pub show_ampm: bool,
    pub show_date: bool,
    pub leading_zero: bool,
    pub font_family: String,
    pub font_weight: u32,
    pub font_size: f32,
    pub color: String,
    pub opacity: f32,
    /// Legacy surface style ("clean" or "card"), kept so older settings files migrate.
    pub style: String,
    /// Layout template: classic, card, tiles, split, poster or bar.
    pub template: Option<String>,
    /// Normalized center of the clock on its display (0..1).
    pub pos_x: f32,
    pub pos_y: f32,
}

impl Default for ClockSettings {
    fn default() -> Self {
        Self {
            use_24h: false,
            show_seconds: false,
            show_ampm: true,
            show_date: false,
            leading_zero: false,
            font_family: "Bahnschrift".to_string(),
            font_weight: 300,
            font_size: 150.0,
            color: "#F2F5FB".to_string(),
            opacity: 0.90,
            style: "card".to_string(),
            template: None,
            pos_x: 0.5,
            pos_y: 0.46,
        }
    }
}

impl ClockSettings {
    pub fn normalize(&mut self) {
        // 720 px leaves headroom for the Wallpaper Engine flip clock look,
        // which uses 600 px digits on a 1440p display.
        self.font_size = self.font_size.clamp(40.0, 720.0);
        self.opacity = self.opacity.clamp(0.10, 1.0);
        self.pos_x = self.pos_x.clamp(0.03, 0.97);
        self.pos_y = self.pos_y.clamp(0.03, 0.97);
        self.font_weight = match self.font_weight {
            0..=349 => 300,
            350..=449 => 400,
            450..=549 => 500,
            550..=649 => 600,
            650..=749 => 700,
            _ => 800,
        };
        if self.font_family.trim().is_empty() {
            self.font_family = "Bahnschrift".to_string();
        }
        if self.style != "clean" && self.style != "card" {
            self.style = "card".to_string();
        }
        let requested = self
            .template
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let template = if CLOCK_TEMPLATES.contains(&requested.as_str()) {
            requested
        } else if self.style == "clean" {
            // Settings saved before templates existed: clean surface becomes Classic.
            "classic".to_string()
        } else {
            "card".to_string()
        };
        self.template = Some(template);
        if let Some(color) = normalize_hex_color(&self.color) {
            self.color = color;
        } else {
            self.color = "#F2F5FB".to_string();
        }
    }

    /// Validated template id; falls back to the legacy surface style.
    pub fn template_id(&self) -> &str {
        match self.template.as_deref() {
            Some(t) if CLOCK_TEMPLATES.contains(&t) => t,
            _ if self.style == "clean" => "classic",
            _ => "card",
        }
    }
}

/// Accepts "#rrggbb" (with or without the hash) and returns "#RRGGBB".
pub fn normalize_hex_color(input: &str) -> Option<String> {
    let raw = input.trim();
    let hex = raw.strip_prefix('#').unwrap_or(raw);
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(format!("#{}", hex.to_ascii_uppercase()))
    } else {
        None
    }
}

/// A solid colour or two-colour gradient used as a desktop background.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Backdrop {
    /// "solid" or "gradient".
    pub kind: String,
    /// Hex colours: one for solid, two (start and end) for gradient.
    pub colors: Vec<String>,
    /// Gradient angle in degrees using CSS conventions (0 points up, 90 points right).
    pub angle: f32,
}

impl Default for Backdrop {
    fn default() -> Self {
        Self {
            kind: "gradient".to_string(),
            colors: vec!["#0F2027".to_string(), "#2C5364".to_string()],
            angle: 135.0,
        }
    }
}

impl Backdrop {
    pub fn normalize(&mut self) {
        let kind = self.kind.trim().to_ascii_lowercase();
        self.kind = if kind == "solid" || kind == "color" {
            "solid".to_string()
        } else {
            "gradient".to_string()
        };
        let colors: Vec<String> = self
            .colors
            .iter()
            .filter_map(|c| normalize_hex_color(c))
            .collect();
        if self.kind == "solid" {
            let first = colors
                .first()
                .cloned()
                .unwrap_or_else(|| "#0F2027".to_string());
            self.colors = vec![first];
        } else {
            let first = colors
                .first()
                .cloned()
                .unwrap_or_else(|| "#0F2027".to_string());
            let second = colors
                .get(1)
                .cloned()
                .unwrap_or_else(|| "#2C5364".to_string());
            self.colors = vec![first, second];
        }
        if !self.angle.is_finite() {
            self.angle = 135.0;
        }
        let angle = ((self.angle.rem_euclid(360.0)) * 10.0).round() / 10.0;
        self.angle = if angle >= 360.0 { 0.0 } else { angle };
    }

    /// Colour used for a solid fill, or the start colour of a gradient.
    pub fn primary(&self) -> &str {
        self.colors.first().map(String::as_str).unwrap_or("#0F2027")
    }

    /// Colour used at the far end of a gradient.
    pub fn secondary(&self) -> &str {
        self.colors
            .get(1)
            .map(String::as_str)
            .unwrap_or_else(|| self.primary())
    }
}

pub const FIT_MODES: [&str; 4] = ["fill", "fit", "center", "stretch"];

pub fn normalize_fit(value: &str) -> String {
    let lower = value.trim().to_ascii_lowercase();
    if FIT_MODES.contains(&lower.as_str()) { lower } else { "fill".to_string() }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplaySettings {
    pub wallpaper: Option<String>,
    pub backdrop: Option<Backdrop>,
    pub clock_enabled: bool,
    /// How an image wallpaper is fitted to this monitor: fill, fit, center or stretch.
    pub fit: String,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            wallpaper: None,
            backdrop: None,
            clock_enabled: false,
            fit: "fill".to_string(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub displays: BTreeMap<String, DisplaySettings>,
    #[serde(default)]
    pub clock: ClockSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub version: u32,
    pub displays: BTreeMap<String, DisplaySettings>,
    pub clock: ClockSettings,
    pub profiles: Vec<Profile>,
    pub active_profile: Option<String>,
    /// Optional preview-only positions for the monitor arrangement stage, in virtual pixels.
    pub layout: BTreeMap<String, [f32; 2]>,
    pub launch_at_startup: bool,
    /// Hide desktop clocks while a fullscreen app (game, video, presentation) covers that display.
    pub hide_clock_fullscreen: bool,
    /// Interface language: "auto" follows Windows, or "en"/"th" force one.
    pub language: String,
    /// Wallpaper Windows showed for each monitor before Glasspaper first changed it.
    /// Kept outside saved profiles so "Restore original" always means this PC's own wallpaper.
    pub original_wallpapers: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            displays: BTreeMap::new(),
            clock: ClockSettings::default(),
            profiles: Vec::new(),
            active_profile: None,
            layout: BTreeMap::new(),
            launch_at_startup: false,
            hide_clock_fullscreen: true,
            language: "auto".to_string(),
            original_wallpapers: BTreeMap::new(),
        }
    }
}

pub fn normalize_language_setting(value: &str) -> String {
    match value.trim().to_ascii_lowercase().as_str() {
        "th" | "thai" => "th".to_string(),
        "en" | "english" => "en".to_string(),
        _ => "auto".to_string(),
    }
}

fn normalize_display(display: &mut DisplaySettings) {
    display.fit = normalize_fit(&display.fit);
    if let Some(backdrop) = display.backdrop.as_mut() {
        backdrop.normalize();
    }
    if let Some(wallpaper) = display.wallpaper.as_mut() {
        let trimmed = wallpaper.trim().to_string();
        if trimmed.is_empty() {
            display.wallpaper = None;
        } else {
            *wallpaper = trimmed;
        }
    }
}

/// Normalize a settings tree loaded from disk or imported from a backup file.
pub fn normalize_settings(settings: &mut Settings) {
    settings.version = SETTINGS_VERSION;
    settings.language = normalize_language_setting(&settings.language);
    settings.clock.normalize();
    for display in settings.displays.values_mut() {
        normalize_display(display);
    }
    let mut seen = std::collections::HashSet::new();
    settings.profiles.retain_mut(|profile| {
        profile.id = profile.id.trim().to_string();
        if profile.id.is_empty() || !seen.insert(profile.id.clone()) {
            return false;
        }
        let name = profile.name.trim();
        profile.name = if name.is_empty() { "Untitled setup".to_string() } else { name.chars().take(60).collect() };
        profile.clock.normalize();
        for display in profile.displays.values_mut() {
            normalize_display(display);
        }
        true
    });
    if let Some(active) = settings.active_profile.as_deref() {
        if !settings.profiles.iter().any(|p| p.id == active) {
            settings.active_profile = None;
        }
    }
}

pub fn settings_from_json(raw: &str) -> Result<Settings, String> {
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|e| format!("That file is not a Glasspaper setup: {e}"))?;
    if !value.is_object() {
        return Err("That file is not a Glasspaper setup: expected a JSON object.".to_string());
    }
    let mut settings: Settings = serde_json::from_value(value).map_err(|e| format!("That file is not a Glasspaper setup: {e}"))?;
    normalize_settings(&mut settings);
    Ok(settings)
}

pub fn settings_to_json(settings: &Settings) -> Result<String, String> {
    serde_json::to_string_pretty(settings).map_err(|e| format!("Could not serialize settings: {e}"))
}

pub fn data_dir() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("GlasspaperNative");
    }
    if let Some(profile) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(profile)
            .join("AppData")
            .join("Roaming")
            .join("GlasspaperNative");
    }
    PathBuf::from(".glasspaper")
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn load() -> Settings {
    let path = settings_path();
    let Ok(raw) = fs::read_to_string(&path) else {
        return Settings::default();
    };
    match settings_from_json(&raw) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("Glasspaper: could not parse settings.json ({err}); using defaults");
            let _ = append_ui_log(&format!("settings parse error: {err}"));
            Settings::default()
        }
    }
}

pub fn save(settings: &Settings) -> Result<(), String> {
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let path = settings_path();
    let json = settings_to_json(settings)?;
    let tmp = dir.join("settings.json.tmp");
    fs::write(&tmp, json.as_bytes()).map_err(|e| format!("Could not write settings: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Could not replace settings file: {e}"))?;
    Ok(())
}

pub fn append_ui_log(line: &str) -> Result<(), String> {
    use std::io::Write;
    let dir = data_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("ui.log"))
        .map_err(|e| e.to_string())?;
    writeln!(file, "{line}").map_err(|e| e.to_string())
}

pub fn new_profile_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("p{:x}", nanos)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_clean_clock_migrates_to_classic() {
        let raw = r#"{"style":"clean","fontSize":320,"use24h":false}"#;
        let mut clock: ClockSettings = serde_json::from_str(raw).unwrap();
        clock.normalize();
        assert_eq!(clock.template.as_deref(), Some("classic"));
        assert_eq!(clock.template_id(), "classic");
    }

    #[test]
    fn legacy_card_clock_migrates_to_card() {
        let raw = r#"{"style":"card"}"#;
        let mut clock: ClockSettings = serde_json::from_str(raw).unwrap();
        clock.normalize();
        assert_eq!(clock.template.as_deref(), Some("card"));
    }

    #[test]
    fn explicit_template_survives_even_with_legacy_style() {
        let raw = r#"{"style":"clean","template":"tiles"}"#;
        let mut clock: ClockSettings = serde_json::from_str(raw).unwrap();
        clock.normalize();
        assert_eq!(clock.template.as_deref(), Some("tiles"));
    }

    #[test]
    fn large_flip_clock_size_is_preserved_and_clamped_at_720() {
        let mut clock: ClockSettings =
            serde_json::from_str(r#"{"fontSize":600,"template":"flip"}"#).unwrap();
        clock.normalize();
        assert_eq!(clock.font_size, 600.0);
        assert_eq!(clock.template.as_deref(), Some("flip"));
        clock.font_size = 900.0;
        clock.normalize();
        assert_eq!(clock.font_size, 720.0);
    }

    #[test]
    fn unknown_template_falls_back_to_legacy_style() {
        let mut clock: ClockSettings =
            serde_json::from_str(r#"{"style":"clean","template":"nope"}"#).unwrap();
        clock.normalize();
        assert_eq!(clock.template.as_deref(), Some("classic"));
        assert_eq!(clock.template_id(), "classic");
    }

    #[test]
    fn backdrop_normalizes_colors_and_angle() {
        let mut b = Backdrop {
            kind: " Gradient ".to_string(),
            colors: vec![
                "0f2027".to_string(),
                "#2c5364ff".to_string(),
                "bad".to_string(),
            ],
            angle: -45.0,
        };
        b.normalize();
        assert_eq!(b.kind, "gradient");
        assert_eq!(b.colors, vec!["#0F2027".to_string(), "#2C5364".to_string()]);
        assert_eq!(b.angle, 315.0);
    }

    #[test]
    fn solid_backdrop_keeps_one_color() {
        let mut b = Backdrop {
            kind: "color".to_string(),
            colors: vec!["#abc123".to_string(), "#ffffff".to_string()],
            angle: 10.0,
        };
        b.normalize();
        assert_eq!(b.kind, "solid");
        assert_eq!(b.colors, vec!["#ABC123".to_string()]);
    }

    #[test]
    fn solid_backdrop_falls_back_to_default_color() {
        let mut b = Backdrop {
            kind: "solid".to_string(),
            colors: vec!["not-a-color".to_string()],
            angle: f32::NAN,
        };
        b.normalize();
        assert_eq!(b.colors, vec!["#0F2027".to_string()]);
        assert_eq!(b.angle, 135.0);
    }

    #[test]
    fn older_settings_default_to_hiding_the_clock_in_fullscreen() {
        let parsed = settings_from_json(r#"{"clock":{"template":"card"}}"#).unwrap();
        assert!(parsed.hide_clock_fullscreen);
        assert!(parsed.original_wallpapers.is_empty());
    }

    #[test]
    fn normalize_settings_drops_empty_and_duplicate_profiles() {
        let raw = r#"{
            "activeProfile": "missing",
            "profiles": [
                {"id": "a", "name": "  Home  ", "clock": {"template": "CLASSIC"}},
                {"id": "a", "name": "Duplicate"},
                {"id": "  ", "name": "No id"}
            ],
            "displays": {"m1": {"wallpaper": "   "}},
            "clock": {"fontSize": 9999}
        }"#;
        let s = settings_from_json(raw).unwrap();
        assert_eq!(s.profiles.len(), 1);
        assert_eq!(s.profiles[0].name, "Home");
        assert_eq!(s.profiles[0].clock.template_id(), "classic");
        assert_eq!(s.active_profile, None);
        assert_eq!(s.displays["m1"].wallpaper, None);
        assert_eq!(s.clock.font_size, 720.0);
    }

    #[test]
    fn setup_export_roundtrips_profiles_and_original_wallpapers() {
        let mut original = Settings::default();
        original.hide_clock_fullscreen = false;
        original.profiles.push(Profile {
            id: "p1".into(),
            name: "Work".into(),
            displays: BTreeMap::new(),
            clock: ClockSettings::default(),
        });
        original.original_wallpapers.insert("monitor-a".into(), r"C:\Pictures\wall.jpg".into());
        let raw = settings_to_json(&original).unwrap();
        let back = settings_from_json(&raw).unwrap();
        assert!(!back.hide_clock_fullscreen);
        assert_eq!(back.profiles.len(), 1);
        assert_eq!(back.original_wallpapers["monitor-a"], r"C:\Pictures\wall.jpg");
    }

    #[test]
    fn malformed_setup_import_is_rejected() {
        assert!(settings_from_json("{not json").is_err());
        assert!(settings_from_json("[]").is_err());
    }

    #[test]
    fn interface_language_accepts_only_auto_en_or_th() {
        assert_eq!(normalize_language_setting("TH"), "th");
        assert_eq!(normalize_language_setting(" english "), "en");
        assert_eq!(normalize_language_setting("fr"), "auto");
        assert_eq!(normalize_language_setting(""), "auto");
        let parsed = settings_from_json(r#"{"clock":{}}"#).unwrap();
        assert_eq!(parsed.language, "auto");
    }

    #[test]
    fn display_fit_defaults_to_fill_and_rejects_unknown_modes() {
        let parsed: DisplaySettings = serde_json::from_str(r#"{"clockEnabled":true}"#).unwrap();
        assert_eq!(parsed.fit, "fill");
        assert!(parsed.clock_enabled);
        assert_eq!(normalize_fit(" FIT "), "fit");
        assert_eq!(normalize_fit("Stretch"), "stretch");
        assert_eq!(normalize_fit("tile"), "fill");
    }
}
