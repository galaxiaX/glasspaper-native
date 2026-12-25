//! OLE drop target that provides live drag-over feedback.
//! Windows sends DragEnter/DragOver while a file is still held over the
//! window, which the older WM_DROPFILES message cannot do. Drop extracts the
//! first dropped path and hands it to the existing image drop handler.

use std::ptr::null_mut;
use windows::core::{implement, Result};
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::{
    IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, OleInitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

#[implement(IDropTarget)]
struct GlasspaperDropTarget {
    hwnd_raw: isize,
}

fn target_hwnd(raw: isize) -> HWND {
    HWND(raw as *mut core::ffi::c_void)
}

fn set_copy_effect(pdweffect: *mut DROPEFFECT) {
    unsafe {
        if !pdweffect.is_null() {
            *pdweffect = DROPEFFECT_COPY;
        }
    }
}

impl IDropTarget_Impl for GlasspaperDropTarget_Impl {
    fn DragEnter(
        &self,
        _pdataobj: windows::core::Ref<'_, IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let hwnd = target_hwnd(self.hwnd_raw);
        crate::with_ui(|u| u.on_drag_hover_screen(hwnd, pt.x, pt.y));
        set_copy_effect(pdweffect);
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let hwnd = target_hwnd(self.hwnd_raw);
        crate::with_ui(|u| u.on_drag_hover_screen(hwnd, pt.x, pt.y));
        set_copy_effect(pdweffect);
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        let hwnd = target_hwnd(self.hwnd_raw);
        crate::with_ui(|u| u.on_drag_leave(hwnd));
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: windows::core::Ref<'_, IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> Result<()> {
        let hwnd = target_hwnd(self.hwnd_raw);
        let mut dropped: Option<String> = None;
        let format = FORMATETC {
            cfFormat: windows::Win32::System::Ole::CF_HDROP.0,
            ptd: null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        if let Ok(data) = pdataobj.ok() {
            let medium = unsafe { data.GetData(&format) };
            if let Ok(mut medium) = medium {
                let hdrop = unsafe { HDROP(medium.u.hGlobal.0) };
                let len = unsafe { DragQueryFileW(hdrop, 0, None) };
                if len > 0 {
                    let mut buf = vec![0u16; len as usize + 1];
                    let copied = unsafe { DragQueryFileW(hdrop, 0, Some(&mut buf)) };
                    if copied > 0 {
                        dropped = Some(String::from_utf16_lossy(&buf[..copied as usize]));
                    }
                }
                unsafe { ReleaseStgMedium(&mut medium) };
            }
        }
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = if dropped.is_some() { DROPEFFECT_COPY } else { DROPEFFECT_NONE };
            }
        }
        if let Some(path) = dropped {
            crate::with_ui(|u| {
                u.on_drag_leave(hwnd);
                u.on_drop_file_screen(hwnd, pt.x, pt.y, &path);
            });
        } else {
            crate::with_ui(|u| u.on_drag_leave(hwnd));
        }
        Ok(())
    }
}

/// Register the window as an OLE drop target. Keeps the returned interface
/// alive until the caller drops it (usually at application exit).
pub fn register(hwnd: HWND) -> Option<IDropTarget> {
    unsafe {
        // OLE drag-and-drop requires OLE to be initialized on this STA thread.
        let _ = OleInitialize(None);
    }
    let target: IDropTarget = GlasspaperDropTarget { hwnd_raw: hwnd.0 as isize }.into();
    match unsafe { RegisterDragDrop(hwnd, &target) } {
        Ok(()) => {
            let _ = crate::settings::append_ui_log("live drag-and-drop registered");
            Some(target)
        }
        Err(err) => {
            eprintln!("Glasspaper: could not register live drag-and-drop: {err}");
            let _ = crate::settings::append_ui_log(&format!("live drag-and-drop registration failed: {err}"));
            None
        }
    }
}

pub fn unregister(hwnd: HWND) {
    if hwnd.0.is_null() {
        return;
    }
    unsafe {
        let _ = RevokeDragDrop(hwnd);
    }
}
