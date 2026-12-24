use windows::core::PWSTR;
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};

/// NUL-terminated UTF-16 buffer for Win32 wide-string arguments.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Owns a COM apartment initialization for the lifetime of the guard.
pub struct ComGuard {
    active: bool,
}

impl ComGuard {
    pub fn new() -> Self {
        // CoInitializeEx returns S_OK, S_FALSE or an error HRESULT.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self { active: hr.0 >= 0 }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.active {
            unsafe { CoUninitialize() };
        }
    }
}

/// Copy a CoTaskMem-allocated wide string and free it.
pub unsafe fn take_pwstr(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const core::ffi::c_void));
    s
}
