use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
use winreg::RegKey;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Glasspaper Native";

pub fn is_enabled() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN_KEY, KEY_READ)
        .ok()
        .and_then(|key| key.get_value::<String, _>(VALUE_NAME).ok())
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

pub fn set_enabled(enable: bool) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if enable {
        let exe = std::env::current_exe().map_err(|e| format!("Could not find app path: {e}"))?;
        let (key, _) = hkcu
            .create_subkey(RUN_KEY)
            .map_err(|e| format!("Could not open startup registry key: {e}"))?;
        let command = format!("\"{}\" --autostart", exe.display());
        key.set_value(VALUE_NAME, &command)
            .map_err(|e| format!("Could not enable startup: {e}"))?;
    } else if let Ok(key) = hkcu.open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE) {
        match key.delete_value(VALUE_NAME) {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(format!("Could not disable startup: {err}")),
        }
    }
    Ok(())
}
