use crate::winutil::ComGuard;
use windows::core::{w, BOOL};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED,
};

/// Installed font families as DirectWrite sees them. Using the same collection
/// for the picker and the desktop clock guarantees previews match what is drawn.
pub fn list_font_families() -> Result<Vec<String>, String> {
    let _com = ComGuard::new();
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
            .map_err(|e| format!("DirectWrite unavailable: {e}"))?;
        let mut collection = None;
        factory
            .GetSystemFontCollection(&mut collection, false)
            .map_err(|e| format!("Could not list fonts: {e}"))?;
        let collection = collection.ok_or_else(|| "Font collection was empty".to_string())?;
        let mut names_out = Vec::new();
        let count = collection.GetFontFamilyCount();
        for i in 0..count {
            let Ok(family) = collection.GetFontFamily(i) else {
                continue;
            };
            let Ok(names) = family.GetFamilyNames() else {
                continue;
            };
            if names.GetCount() == 0 {
                continue;
            }
            let mut index = 0u32;
            let mut exists = BOOL(0);
            if names
                .FindLocaleName(w!("en-us"), &mut index, &mut exists)
                .is_err()
                || !exists.as_bool()
            {
                index = 0;
            }
            let Ok(len) = names.GetStringLength(index) else {
                continue;
            };
            let mut buf = vec![0u16; len as usize + 1];
            if names.GetString(index, &mut buf).is_err() {
                continue;
            }
            let name = String::from_utf16_lossy(&buf[..len as usize]);
            if !name.trim().is_empty() && !name.starts_with('@') {
                names_out.push(name);
            }
        }
        names_out.sort_by_key(|n| n.to_lowercase());
        names_out.dedup();
        Ok(names_out)
    }
}
