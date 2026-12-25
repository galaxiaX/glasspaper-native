//! Minimal MSAA (IAccessible) server for Glasspaper's custom-drawn controls.
//! Windows UI Automation falls back to this MSAA proxy, so screen readers can
//! discover names, roles, states, values and screen locations of every visible
//! control. Children are exposed virtually by 1-based child id.

use crate::ui::{self, Act, BgTab, ClockFlag, DragKind, Hit, Modal, Page, UiState};
use std::ffi::c_void;
use std::sync::OnceLock;
use windows::core::GUID;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Accessibility::NotifyWinEvent;
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowRect};

const S_OK: i32 = 0;
const S_FALSE: i32 = 1;
const E_NOTIMPL: i32 = 0x80004001u32 as i32;
const E_NOINTERFACE: i32 = 0x80004002u32 as i32;
const E_INVALIDARG: i32 = 0x80070057u32 as i32;
const E_OUTOFMEMORY: i32 = 0x8007000Eu32 as i32;
const DISP_E_UNKNOWNNAME: i32 = 0x80020006u32 as i32;
const DISP_E_MEMBERNOTFOUND: i32 = 0x80020003u32 as i32;

const OBJID_CLIENT_ID: i32 = -4;
const OBJID_CLIENT_UIA_ROOT: u32 = 0xFFFFFFE7;
const EVENT_OBJECT_FOCUS: u32 = 0x8005;

pub const ROLE_SYSTEM_WINDOW: i32 = 9;
pub const ROLE_SYSTEM_PUSHBUTTON: i32 = 43;
pub const ROLE_SYSTEM_CHECKBUTTON: i32 = 44;
pub const ROLE_SYSTEM_RADIOBUTTON: i32 = 45;
pub const ROLE_SYSTEM_PAGETAB: i32 = 37;
pub const ROLE_SYSTEM_SLIDER: i32 = 51;

const STATE_SYSTEM_UNAVAILABLE: i32 = 0x1;
const STATE_SYSTEM_SELECTED: i32 = 0x2;
const STATE_SYSTEM_FOCUSED: i32 = 0x4;
const STATE_SYSTEM_CHECKED: i32 = 0x10;
const STATE_SYSTEM_FOCUSABLE: i32 = 0x100000;
const STATE_SYSTEM_SELECTABLE: i32 = 0x200000;

const SELFLAG_TAKEFOCUS: i32 = 1;
const SELFLAG_TAKESELECTION: i32 = 2;
const SELFLAG_EXTENDSELECTION: i32 = 4;
const SELFLAG_ADDSELECTION: i32 = 8;

const VT_EMPTY: u16 = 0;
const VT_I4: u16 = 3;
const VT_DISPATCH: u16 = 9;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Variant {
    vt: u16,
    r1: u16,
    r2: u16,
    r3: u16,
    data: [usize; 2],
}

impl Variant {
    fn empty() -> Self {
        Self { vt: VT_EMPTY, r1: 0, r2: 0, r3: 0, data: [0; 2] }
    }
    fn i4(value: i32) -> Self {
        Self { vt: VT_I4, r1: 0, r2: 0, r3: 0, data: [value as i64 as usize, 0] }
    }
    fn dispatch(value: *mut c_void) -> Self {
        Self { vt: VT_DISPATCH, r1: 0, r2: 0, r3: 0, data: [value as usize, 0] }
    }
    fn as_i4(&self) -> i32 {
        self.data[0] as i32
    }
}

#[repr(C)]
pub struct AccObj {
    vtbl: *const AccVtbl,
    refcount: i32,
}

type QiFn = unsafe extern "system" fn(*mut AccObj, *const GUID, *mut *mut c_void) -> i32;
type RefFn = unsafe extern "system" fn(*mut AccObj) -> u32;

#[repr(C)]
struct AccVtbl {
    query_interface: QiFn,
    add_ref: RefFn,
    release: RefFn,
    get_type_info_count: unsafe extern "system" fn(*mut AccObj, *mut u32) -> i32,
    get_type_info: unsafe extern "system" fn(*mut AccObj, u32, u32, *mut *mut c_void) -> i32,
    get_ids_of_names: unsafe extern "system" fn(*mut AccObj, *const GUID, *const *const u16, u32, u32, *mut i32) -> i32,
    invoke: unsafe extern "system" fn(*mut AccObj, i32, *const GUID, u32, u16, *const c_void, *mut Variant, *mut c_void, *mut u32) -> i32,
    get_acc_parent: unsafe extern "system" fn(*mut AccObj, *mut *mut c_void) -> i32,
    get_acc_child_count: unsafe extern "system" fn(*mut AccObj, *mut i32) -> i32,
    get_acc_child: unsafe extern "system" fn(*mut AccObj, Variant, *mut *mut c_void) -> i32,
    get_acc_name: unsafe extern "system" fn(*mut AccObj, Variant, *mut *mut u16) -> i32,
    get_acc_value: unsafe extern "system" fn(*mut AccObj, Variant, *mut *mut u16) -> i32,
    get_acc_description: unsafe extern "system" fn(*mut AccObj, Variant, *mut *mut u16) -> i32,
    get_acc_role: unsafe extern "system" fn(*mut AccObj, Variant, *mut Variant) -> i32,
    get_acc_state: unsafe extern "system" fn(*mut AccObj, Variant, *mut Variant) -> i32,
    get_acc_help: unsafe extern "system" fn(*mut AccObj, Variant, *mut *mut u16) -> i32,
    get_acc_help_topic: unsafe extern "system" fn(*mut AccObj, *mut *mut u16, Variant, *mut i32) -> i32,
    get_acc_keyboard_shortcut: unsafe extern "system" fn(*mut AccObj, Variant, *mut *mut u16) -> i32,
    get_acc_focus: unsafe extern "system" fn(*mut AccObj, *mut Variant) -> i32,
    get_acc_selection: unsafe extern "system" fn(*mut AccObj, *mut Variant) -> i32,
    get_acc_default_action: unsafe extern "system" fn(*mut AccObj, Variant, *mut *mut u16) -> i32,
    acc_select: unsafe extern "system" fn(*mut AccObj, i32, Variant) -> i32,
    acc_location: unsafe extern "system" fn(*mut AccObj, *mut i32, *mut i32, *mut i32, *mut i32, Variant) -> i32,
    acc_navigate: unsafe extern "system" fn(*mut AccObj, i32, Variant, *mut Variant) -> i32,
    acc_hit_test: unsafe extern "system" fn(*mut AccObj, i32, i32, *mut Variant) -> i32,
    acc_do_default_action: unsafe extern "system" fn(*mut AccObj, Variant) -> i32,
    put_acc_name: unsafe extern "system" fn(*mut AccObj, Variant, *mut u16) -> i32,
    put_acc_value: unsafe extern "system" fn(*mut AccObj, Variant, *mut u16) -> i32,
}

static ACC_VTBL: AccVtbl = AccVtbl {
    query_interface: acc_query_interface,
    add_ref: acc_add_ref,
    release: acc_release,
    get_type_info_count: acc_get_type_info_count,
    get_type_info: acc_get_type_info,
    get_ids_of_names: acc_get_ids_of_names,
    invoke: acc_invoke,
    get_acc_parent: acc_get_parent,
    get_acc_child_count: acc_get_child_count,
    get_acc_child: acc_get_child,
    get_acc_name: acc_get_name,
    get_acc_value: acc_get_value,
    get_acc_description: acc_get_description,
    get_acc_role: acc_get_role,
    get_acc_state: acc_get_state,
    get_acc_help: acc_get_help,
    get_acc_help_topic: acc_get_help_topic,
    get_acc_keyboard_shortcut: acc_get_keyboard_shortcut,
    get_acc_focus: acc_get_focus,
    get_acc_selection: acc_get_selection,
    get_acc_default_action: acc_get_default_action,
    acc_select: acc_select,
    acc_location: acc_location,
    acc_navigate: acc_navigate,
    acc_hit_test: acc_hit_test,
    acc_do_default_action: acc_do_default_action,
    put_acc_name: acc_put_name,
    put_acc_value: acc_put_value,
};

static IID_IACCESSIBLE: GUID = GUID { data1: 0x618736e0, data2: 0x3c3d, data3: 0x11cf, data4: [0x81, 0x0c, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71] };
static IID_IDISPATCH: GUID = GUID { data1: 0x00020400, data2: 0, data3: 0, data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46] };
static IID_IUNKNOWN: GUID = GUID { data1: 0x00000000, data2: 0, data3: 0, data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46] };

#[link(name = "oleacc")]
unsafe extern "system" {
    fn LresultFromObject(riid: *const GUID, wparam: WPARAM, punk: *mut c_void) -> LRESULT;
}

#[link(name = "oleaut32")]
unsafe extern "system" {
    fn SysAllocString(psz: *const u16) -> *mut u16;
}

static ROOT_PTR: OnceLock<usize> = OnceLock::new();

fn root_obj() -> *mut AccObj {
    let addr = *ROOT_PTR.get_or_init(|| {
        Box::into_raw(Box::new(AccObj { vtbl: &ACC_VTBL, refcount: 1_000_000 })) as usize
    });
    addr as *mut AccObj
}

pub unsafe fn handle_wm_getobject(wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let objid = lparam.0 as u32;
    if objid == OBJID_CLIENT_UIA_ROOT {
        // Decline the UIA root object id so UIA uses the MSAA proxy.
        return Some(LRESULT(0));
    }
    if objid == OBJID_CLIENT_ID as u32 {
        let root = root_obj();
        let res = unsafe { LresultFromObject(&IID_IACCESSIBLE, wparam, root as *mut c_void) };
        return Some(res);
    }
    None
}

/// Notify screen readers that keyboard/accessibility focus moved to another child.
pub fn notify_focus_state(hwnd: HWND, state: &UiState) {
    if hwnd.0.is_null() {
        return;
    }
    let child = state
        .focus
        .as_ref()
        .and_then(|k| ui::hit_index_for_key(&state.hits, k))
        .and_then(|raw| accessible_hits(&state.hits).iter().position(|i| *i == raw))
        .map(|p| p as i32 + 1)
        .unwrap_or(0);
    unsafe {
        NotifyWinEvent(EVENT_OBJECT_FOCUS, hwnd, OBJID_CLIENT_ID, child);
    }
}

fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

unsafe fn alloc_bstr(s: &str) -> *mut u16 {
    let wide: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { SysAllocString(wide.as_ptr()) }
}

fn set_bstr(out: *mut *mut u16, text: &str) -> i32 {
    unsafe {
        if out.is_null() { return E_INVALIDARG; }
        *out = alloc_bstr(text);
        if (*out).is_null() { E_OUTOFMEMORY } else { S_OK }
    }
}

/// Interactive hit indices exposed as MSAA children. Drag-only sliders are
/// included, while drawing-only hit regions are skipped.
fn accessible_hits(hits: &[Hit]) -> Vec<usize> {
    hits.iter()
        .enumerate()
        .filter(|(_, h)| {
            !matches!(h.act, Act::Noop)
                || matches!(h.drag, Some(DragKind::BgAngle | DragKind::FontSize | DragKind::Opacity))
        })
        .map(|(i, _)| i)
        .collect()
}

fn target_raw(state: &UiState, var: &Variant, root_self: bool) -> Option<Option<usize>> {
    // Returns Some(None) for the root itself, Some(Some(raw)) for a child.
    match var.vt {
        VT_EMPTY => Some(None),
        VT_I4 => {
            let id = var.as_i4();
            if id == 0 && root_self { return Some(None); }
            if id <= 0 { return None; }
            let access = accessible_hits(&state.hits);
            access.get((id - 1) as usize).copied().map(Some)
        }
        VT_DISPATCH => Some(None),
        _ => None,
    }
}

fn monitor_name(state: &UiState, id: &str) -> String {
    state.app.monitors.iter().find(|m| m.id == id).map(|m| m.label.clone()).unwrap_or_else(|| id.to_string())
}

fn profile_name(state: &UiState, id: &str) -> String {
    state.app.settings.profiles.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_else(|| id.to_string())
}

fn page_name(page: Page) -> &'static str {
    match page {
        Page::Displays => "Displays",
        Page::Clock => "Clock",
        Page::Profiles => "Profiles",
        Page::General => "General",
    }
}

fn fit_label(fit: &str) -> &'static str {
    match fit {
        "fill" => "Fill",
        "fit" => "Fit",
        "center" => "Center",
        "stretch" => "Stretch",
        _ => "Fill",
    }
}

fn hit_name(state: &UiState, raw: usize) -> String {
    let Some(hit) = state.hits.get(raw) else { return String::new() };
    if let Some(drag) = hit.drag {
        if matches!(hit.act, Act::Noop) {
            return match drag {
                DragKind::BgAngle => "Gradient angle".to_string(),
                DragKind::FontSize => "Clock font size".to_string(),
                DragKind::Opacity => "Clock opacity".to_string(),
                _ => "Adjust".to_string(),
            };
        }
    }
    match &hit.act {
        Act::Noop => String::new(),
        Act::Nav(p) => format!("{} tab", page_name(*p)),
        Act::WinClose => "Close settings and keep running in the tray".to_string(),
        Act::WinMin => "Minimise".to_string(),
        Act::WinMax => "Maximise or restore".to_string(),
        Act::SelectMonitor(id) => format!("Display {}", monitor_name(state, id)),
        Act::ResetLayout => "Reset layout".to_string(),
        Act::BgTab(tab) => match tab {
            BgTab::Image => "Background: image".to_string(),
            BgTab::Solid => "Background: solid colour".to_string(),
            BgTab::Gradient => "Background: gradient".to_string(),
        },
        Act::ChooseWallpaper(id) => format!("Choose image for {}", monitor_name(state, id)),
        Act::ClearWallpaper(id) => format!("Clear background for {}", monitor_name(state, id)),
        Act::RestoreOriginal(id) => format!("Restore original wallpaper for {}", monitor_name(state, id)),
        Act::SetFit(id, fit) => format!("Image fit for {}: {}", monitor_name(state, id), fit_label(fit)),
        Act::BgSolid(hex) => format!("Solid colour {}", hex),
        Act::BgSolidCustom => "Custom solid colour".to_string(),
        Act::BgGradPreset(i) => format!("Gradient preset {}", ui::GRADIENT_PRESETS.get(*i).map(|p| p.0).unwrap_or("")),
        Act::BgGradFrom => "Gradient start colour".to_string(),
        Act::BgGradTo => "Gradient end colour".to_string(),
        Act::ToggleClock(id) => format!("Desktop clock on {}", monitor_name(state, id)),
        Act::OpenClock(id) => format!("Open clock settings for {}", monitor_name(state, id)),
        Act::PreviewMonitor(id) => format!("Preview clock on {}", monitor_name(state, id)),
        Act::PickTemplate(i) => format!("Clock template: {}", ui::TEMPLATES.get(*i).map(|t| t.1).unwrap_or("")),
        Act::ClockFlag(flag) => match flag {
            ClockFlag::Use24h => "24-hour time".to_string(),
            ClockFlag::Seconds => "Show seconds".to_string(),
            ClockFlag::Ampm => "Show AM or PM".to_string(),
            ClockFlag::Date => "Show date".to_string(),
            ClockFlag::LeadingZero => "Leading zero".to_string(),
        },
        Act::SetHour24(v) => if *v { "24-hour".to_string() } else { "12-hour".to_string() },
        Act::Weight(w) => format!("Font weight: {}", ui::WEIGHTS.iter().find(|x| x.0 == *w).map(|x| x.1).unwrap_or("Custom")),
        Act::OpenFontPicker => "Choose a font".to_string(),
        Act::PickFont(name) => format!("Font: {}", name),
        Act::PosPreset(i) => ["Center", "Top left", "Top right", "Bottom left", "Bottom right"].get(*i as usize).unwrap_or(&"Position preset").to_string(),
        Act::ClockColorPreset(i) => format!("Clock colour: {}", ui::COLOR_PRESETS.get(*i).map(|c| c.0).unwrap_or("")),
        Act::ClockColorCustom => "Custom clock colour".to_string(),
        Act::ProfileApply(id) => format!("Apply profile: {}", profile_name(state, id)),
        Act::ProfileUpdate(id) => format!("Update profile: {}", profile_name(state, id)),
        Act::ProfileDelete(id) => format!("Delete profile: {}", profile_name(state, id)),
        Act::ProfileRename(id) => format!("Rename profile: {}", profile_name(state, id)),
        Act::SaveProfile => "Save current setup".to_string(),
        Act::ToggleStartup => "Launch at startup".to_string(),
        Act::ToggleHideFullscreen => "Hide the clock in fullscreen apps".to_string(),
        Act::SetUiLanguage(v) => match v.as_str() {
            "en" => "Interface language: English".to_string(),
            "th" => "Interface language: Thai".to_string(),
            _ => "Interface language: follow Windows".to_string(),
        },
        Act::ExportSetup => "Export backup".to_string(),
        Act::ImportSetup => "Import backup".to_string(),
        Act::ImportWe => "Import from Wallpaper Engine".to_string(),
        Act::OpenFolder => "Open data folder".to_string(),
        Act::ModalConfirm => match &state.modal {
            Some(Modal::SaveProfile { .. }) => "Save profile".to_string(),
            Some(Modal::RenameProfile { .. }) => "Rename profile".to_string(),
            Some(Modal::DeleteProfile { .. }) => "Delete profile".to_string(),
            _ => "OK".to_string(),
        },
        Act::ModalCancel => "Cancel".to_string(),
    }
}

fn hit_name_localized(state: &UiState, raw: usize) -> String {
    let name = hit_name(state, raw);
    if state.app.ui_is_thai() {
        crate::i18n::translate(&name).into_owned()
    } else {
        name
    }
}

fn hit_role(hit: &Hit) -> i32 {
    if matches!(hit.act, Act::Noop) {
        return if matches!(hit.drag, Some(DragKind::BgAngle | DragKind::FontSize | DragKind::Opacity)) {
            ROLE_SYSTEM_SLIDER
        } else {
            ROLE_SYSTEM_PUSHBUTTON
        };
    }
    match &hit.act {
        Act::Nav(_) => ROLE_SYSTEM_PAGETAB,
        Act::ClockFlag(_) | Act::ToggleClock(_) | Act::ToggleStartup | Act::ToggleHideFullscreen => ROLE_SYSTEM_CHECKBUTTON,
        Act::BgTab(_) | Act::SetFit(_, _) | Act::SetHour24(_) | Act::Weight(_) | Act::PickTemplate(_) | Act::ClockColorPreset(_) | Act::SetUiLanguage(_) => ROLE_SYSTEM_RADIOBUTTON,
        _ => ROLE_SYSTEM_PUSHBUTTON,
    }
}

/// Returns Some(checked) only for checkable controls.
fn hit_checked(state: &UiState, hit: &Hit) -> Option<bool> {
    let clock = &state.app.settings.clock;
    match &hit.act {
        Act::ClockFlag(ClockFlag::Use24h) => Some(clock.use_24h),
        Act::ClockFlag(ClockFlag::Seconds) => Some(clock.show_seconds),
        Act::ClockFlag(ClockFlag::Ampm) => Some(clock.show_ampm),
        Act::ClockFlag(ClockFlag::Date) => Some(clock.show_date),
        Act::ClockFlag(ClockFlag::LeadingZero) => Some(clock.leading_zero),
        Act::ToggleClock(id) => Some(state.app.display(id).clock_enabled),
        Act::ToggleStartup => Some(state.app.launch_enabled),
        Act::ToggleHideFullscreen => Some(state.app.settings.hide_clock_fullscreen),
        Act::SetHour24(v) => Some(clock.use_24h == *v),
        Act::Weight(w) => Some(clock.font_weight == *w),
        Act::PickTemplate(i) => Some(ui::TEMPLATES.get(*i).map(|t| t.0 == clock.template_id()).unwrap_or(false)),
        Act::ClockColorPreset(i) => Some(ui::COLOR_PRESETS.get(*i).map(|c| clock.color.eq_ignore_ascii_case(c.1)).unwrap_or(false)),
        Act::SetFit(id, fit) => Some(state.app.display(id).fit == *fit),
        Act::SetUiLanguage(v) => Some(crate::settings::normalize_language_setting(&state.app.settings.language) == crate::settings::normalize_language_setting(v)),
        Act::BgTab(tab) => {
            let active = state.bg_tabs.get(&state.selected_monitor).copied().or_else(|| {
                state.app.display(&state.selected_monitor).backdrop.map(|b| if b.kind == "solid" { BgTab::Solid } else { BgTab::Gradient })
            }).unwrap_or(BgTab::Image);
            Some(active == *tab)
        }
        Act::Nav(p) => Some(state.page == *p),
        _ => None,
    }
}

fn hit_state(state: &UiState, raw: usize) -> i32 {
    let Some(hit) = state.hits.get(raw) else { return STATE_SYSTEM_UNAVAILABLE };
    let role = hit_role(hit);
    let mut st = STATE_SYSTEM_FOCUSABLE;
    if role == ROLE_SYSTEM_CHECKBUTTON || role == ROLE_SYSTEM_RADIOBUTTON || role == ROLE_SYSTEM_PAGETAB || role == ROLE_SYSTEM_SLIDER || role == ROLE_SYSTEM_PUSHBUTTON {
        st |= STATE_SYSTEM_SELECTABLE;
    }
    if let Some(checked) = hit_checked(state, hit) {
        if checked {
            st |= STATE_SYSTEM_CHECKED;
            if role == ROLE_SYSTEM_RADIOBUTTON || role == ROLE_SYSTEM_PAGETAB {
                st |= STATE_SYSTEM_SELECTED;
            }
        }
    }
    if let Some(key) = state.focus.as_ref() {
        if let Some(focused_raw) = ui::hit_index_for_key(&state.hits, key) {
            if focused_raw == raw {
                st |= STATE_SYSTEM_FOCUSED;
            }
        }
    }
    st
}

fn hit_value(state: &UiState, hit: &Hit) -> Option<String> {
    let clock = &state.app.settings.clock;
    match hit.drag {
        Some(DragKind::BgAngle) if matches!(hit.act, Act::Noop) => {
            let angle = state.app.display(&state.selected_monitor).backdrop
                .map(|b| b.angle)
                .unwrap_or(ui::DEFAULT_GRADIENT.3);
            Some(format!("{} degrees", angle.round() as i32))
        }
        Some(DragKind::FontSize) if matches!(hit.act, Act::Noop) => Some(format!("{} pixels", clock.font_size.round() as i32)),
        Some(DragKind::Opacity) if matches!(hit.act, Act::Noop) => Some(format!("{} percent", (clock.opacity * 100.0).round() as i32)),
        _ => None,
    }
}

fn default_action(state: &UiState, hit: &Hit) -> &'static str {
    match hit_role(hit) {
        ROLE_SYSTEM_CHECKBUTTON => if hit_checked(state, hit).unwrap_or(false) { "Uncheck" } else { "Check" },
        ROLE_SYSTEM_RADIOBUTTON | ROLE_SYSTEM_PAGETAB => "Select",
        ROLE_SYSTEM_SLIDER => "Adjust",
        _ => "Press",
    }
}

fn acc_count() -> i32 {
    crate::with_ui_ref(|u| accessible_hits(&u.state.hits).len() as i32).unwrap_or(0)
}

fn raw_for_child(state: &UiState, id: i32) -> Option<usize> {
    if id <= 0 { return None; }
    accessible_hits(&state.hits).get((id - 1) as usize).copied()
}

fn client_origin(hwnd: HWND) -> Option<POINT> {
    if hwnd.0.is_null() { return None; }
    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        if ClientToScreen(hwnd, &mut pt).as_bool() { Some(pt) } else { None }
    }
}

// ------------------------- IUnknown / IDispatch -------------------------

unsafe extern "system" fn acc_query_interface(obj: *mut AccObj, riid: *const GUID, ppv: *mut *mut c_void) -> i32 {
    unsafe {
        if obj.is_null() || riid.is_null() || ppv.is_null() { return E_INVALIDARG; }
        let iid = &*riid;
        if guid_eq(iid, &IID_IUNKNOWN) || guid_eq(iid, &IID_IDISPATCH) || guid_eq(iid, &IID_IACCESSIBLE) {
            (*obj).refcount += 1;
            *ppv = obj as *mut c_void;
            S_OK
        } else {
            *ppv = std::ptr::null_mut();
            E_NOINTERFACE
        }
    }
}

unsafe extern "system" fn acc_add_ref(obj: *mut AccObj) -> u32 {
    unsafe {
        if obj.is_null() { return 0; }
        (*obj).refcount += 1;
        (*obj).refcount as u32
    }
}

unsafe extern "system" fn acc_release(obj: *mut AccObj) -> u32 {
    unsafe {
        if obj.is_null() { return 0; }
        if (*obj).refcount > 1_000_000 { (*obj).refcount -= 1; }
        (*obj).refcount as u32
    }
}

unsafe extern "system" fn acc_get_type_info_count(_obj: *mut AccObj, count: *mut u32) -> i32 {
    unsafe { if !count.is_null() { *count = 0; } }
    S_OK
}

unsafe extern "system" fn acc_get_type_info(_obj: *mut AccObj, _ti: u32, _lcid: u32, _out: *mut *mut c_void) -> i32 { E_NOTIMPL }
unsafe extern "system" fn acc_get_ids_of_names(_obj: *mut AccObj, _riid: *const GUID, _names: *const *const u16, _count: u32, _lcid: u32, _ids: *mut i32) -> i32 { DISP_E_UNKNOWNNAME }
unsafe extern "system" fn acc_invoke(_obj: *mut AccObj, _id: i32, _riid: *const GUID, _lcid: u32, _flags: u16, _params: *const c_void, _result: *mut Variant, _excep: *mut c_void, _arg_err: *mut u32) -> i32 { DISP_E_MEMBERNOTFOUND }

// ------------------------- IAccessible -------------------------

unsafe extern "system" fn acc_get_parent(_obj: *mut AccObj, parent: *mut *mut c_void) -> i32 {
    unsafe { if !parent.is_null() { *parent = std::ptr::null_mut(); } }
    S_FALSE
}

unsafe extern "system" fn acc_get_child_count(_obj: *mut AccObj, count: *mut i32) -> i32 {
    if count.is_null() { return E_INVALIDARG; }
    unsafe { *count = acc_count(); }
    S_OK
}

unsafe extern "system" fn acc_get_child(_obj: *mut AccObj, _var_child: Variant, ppdisp: *mut *mut c_void) -> i32 {
    // All children are simple virtual elements identified by child id.
    unsafe { if !ppdisp.is_null() { *ppdisp = std::ptr::null_mut(); } }
    S_FALSE
}

unsafe extern "system" fn acc_get_name(_obj: *mut AccObj, var_child: Variant, name: *mut *mut u16) -> i32 {
    if name.is_null() { return E_INVALIDARG; }
    let result = crate::with_ui_ref(|u| {
        match target_raw(&u.state, &var_child, true) {
            Some(None) => Some(if u.state.app.ui_is_thai() {
                "การตั้งค่า Glasspaper".to_string()
            } else {
                "Glasspaper Native settings".to_string()
            }),
            Some(Some(raw)) => Some(hit_name_localized(&u.state, raw)),
            None => None,
        }
    });
    match result.flatten() {
        Some(text) => set_bstr(name, &text),
        None => {
            unsafe { *name = std::ptr::null_mut(); }
            S_FALSE
        }
    }
}

unsafe extern "system" fn acc_get_value(_obj: *mut AccObj, var_child: Variant, value: *mut *mut u16) -> i32 {
    if value.is_null() { return E_INVALIDARG; }
    let text = crate::with_ui_ref(|u| {
        match target_raw(&u.state, &var_child, true) {
            Some(Some(raw)) => u.state.hits.get(raw).and_then(|h| hit_value(&u.state, h)),
            _ => None,
        }
    }).flatten();
    match text {
        Some(t) => set_bstr(value, &t),
        None => {
            unsafe { *value = std::ptr::null_mut(); }
            S_FALSE
        }
    }
}

unsafe extern "system" fn acc_get_description(_obj: *mut AccObj, _var_child: Variant, desc: *mut *mut u16) -> i32 {
    unsafe { if !desc.is_null() { *desc = std::ptr::null_mut(); } }
    S_FALSE
}

unsafe extern "system" fn acc_get_role(_obj: *mut AccObj, var_child: Variant, role: *mut Variant) -> i32 {
    if role.is_null() { return E_INVALIDARG; }
    let result = crate::with_ui_ref(|u| {
        match target_raw(&u.state, &var_child, true) {
            Some(None) => Some(ROLE_SYSTEM_WINDOW),
            Some(Some(raw)) => u.state.hits.get(raw).map(hit_role),
            None => None,
        }
    }).flatten();
    unsafe {
        *role = match result {
            Some(r) => Variant::i4(r),
            None => return S_FALSE,
        };
    }
    S_OK
}

unsafe extern "system" fn acc_get_state(_obj: *mut AccObj, var_child: Variant, state: *mut Variant) -> i32 {
    if state.is_null() { return E_INVALIDARG; }
    let result = crate::with_ui_ref(|u| {
        match target_raw(&u.state, &var_child, true) {
            Some(None) => Some(0),
            Some(Some(raw)) => Some(hit_state(&u.state, raw)),
            None => None,
        }
    }).flatten();
    unsafe {
        *state = match result {
            Some(s) => Variant::i4(s),
            None => return S_FALSE,
        };
    }
    S_OK
}

unsafe extern "system" fn acc_get_help(_obj: *mut AccObj, _var_child: Variant, help: *mut *mut u16) -> i32 {
    unsafe { if !help.is_null() { *help = std::ptr::null_mut(); } }
    S_FALSE
}

unsafe extern "system" fn acc_get_help_topic(_obj: *mut AccObj, file: *mut *mut u16, _var: Variant, topic: *mut i32) -> i32 {
    unsafe {
        if !file.is_null() { *file = std::ptr::null_mut(); }
        if !topic.is_null() { *topic = 0; }
    }
    S_FALSE
}

unsafe extern "system" fn acc_get_keyboard_shortcut(_obj: *mut AccObj, _var_child: Variant, shortcut: *mut *mut u16) -> i32 {
    unsafe { if !shortcut.is_null() { *shortcut = std::ptr::null_mut(); } }
    S_FALSE
}

fn set_child_id(out: *mut Variant, state: &UiState) -> i32 {
    if out.is_null() { return E_INVALIDARG; }
    let focused_raw = state.focus.as_ref().and_then(|k| ui::hit_index_for_key(&state.hits, k));
    if let Some(raw) = focused_raw {
        if let Some(pos) = accessible_hits(&state.hits).iter().position(|i| *i == raw) {
            unsafe { *out = Variant::i4(pos as i32 + 1); }
            return S_OK;
        }
    }
    unsafe { *out = Variant::empty(); }
    S_FALSE
}

unsafe extern "system" fn acc_get_focus(_obj: *mut AccObj, out: *mut Variant) -> i32 {
    if out.is_null() { return E_INVALIDARG; }
    crate::with_ui_ref(|u| set_child_id(out, &u.state)).unwrap_or(S_FALSE)
}

unsafe extern "system" fn acc_get_selection(_obj: *mut AccObj, out: *mut Variant) -> i32 {
    if out.is_null() { return E_INVALIDARG; }
    crate::with_ui_ref(|u| set_child_id(out, &u.state)).unwrap_or(S_FALSE)
}

unsafe extern "system" fn acc_get_default_action(_obj: *mut AccObj, var_child: Variant, action: *mut *mut u16) -> i32 {
    if action.is_null() { return E_INVALIDARG; }
    let text = crate::with_ui_ref(|u| {
        match target_raw(&u.state, &var_child, true) {
            Some(None) => Some(String::new()),
            Some(Some(raw)) => u.state.hits.get(raw).map(|h| default_action(&u.state, h).to_string()),
            None => None,
        }
    }).flatten();
    match text {
        Some(t) => set_bstr(action, &t),
        None => {
            unsafe { *action = std::ptr::null_mut(); }
            S_FALSE
        }
    }
}

unsafe extern "system" fn acc_select(_obj: *mut AccObj, flags: i32, var_child: Variant) -> i32 {
    let raw = crate::with_ui_ref(|u| match target_raw(&u.state, &var_child, true) { Some(Some(r)) => Some(r), _ => None }).flatten();
    let Some(raw) = raw else { return S_FALSE; };
    if flags & (SELFLAG_TAKEFOCUS | SELFLAG_TAKESELECTION | SELFLAG_EXTENDSELECTION | SELFLAG_ADDSELECTION) != 0 {
        crate::with_ui(|u| u.accessible_set_focus_raw(raw));
    }
    if flags & (SELFLAG_TAKESELECTION | SELFLAG_EXTENDSELECTION | SELFLAG_ADDSELECTION) != 0 {
        crate::with_ui(|u| u.accessible_activate_raw(raw));
    }
    S_OK
}

unsafe extern "system" fn acc_location(_obj: *mut AccObj, left: *mut i32, top: *mut i32, width: *mut i32, height: *mut i32, var_child: Variant) -> i32 {
    let rects = crate::with_ui_ref(|u| {
        let hwnd = u.hwnd;
        if hwnd.0.is_null() { return None; }
        if let Some(raw) = match target_raw(&u.state, &var_child, true) { Some(Some(r)) => Some(r), _ => None } {
            let h = u.state.hits.get(raw)?;
            let scale = u.dpi_scale.max(0.1);
            let mut pt = POINT { x: 0, y: 0 };
            if unsafe { !ClientToScreen(hwnd, &mut pt).as_bool() } { return None; }
            let x = pt.x + (h.rect.x * scale).round() as i32;
            let y = pt.y + (h.rect.y * scale).round() as i32;
            let w = (h.rect.w * scale).round().max(1.0) as i32;
            let hh = (h.rect.h * scale).round().max(1.0) as i32;
            return Some((x, y, w, hh));
        }
        let mut rc = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rc) }.is_ok() {
            Some((rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top))
        } else { None }
    }).flatten();
    let Some((x, y, w, h)) = rects else { return S_FALSE; };
    unsafe {
        if !left.is_null() { *left = x; }
        if !top.is_null() { *top = y; }
        if !width.is_null() { *width = w; }
        if !height.is_null() { *height = h; }
    }
    S_OK
}

unsafe extern "system" fn acc_navigate(_obj: *mut AccObj, nav_dir: i32, var_start: Variant, out: *mut Variant) -> i32 {
    if out.is_null() { return E_INVALIDARG; }
    let id = crate::with_ui_ref(|u| {
        let access = accessible_hits(&u.state.hits);
        if access.is_empty() { return None; }
        let start: Option<i32> = match var_start.vt {
            VT_I4 if var_start.as_i4() > 0 => Some(var_start.as_i4() - 1),
            VT_I4 if var_start.as_i4() == 0 => Some(0),
            VT_EMPTY => {
                let focused = u.state.focus.as_ref().and_then(|k| ui::hit_index_for_key(&u.state.hits, k));
                Some(focused.and_then(|r| access.iter().position(|i| *i == r)).map(|p| p as i32).unwrap_or(-1))
            }
            _ => None,
        };
        let n = access.len() as i32;
        let next = match nav_dir {
            1 | 6 => match start { Some(i) if i > 0 => i - 1, _ => -1 },
            2 | 5 => match start { Some(i) if i >= -1 => i + 1, _ => -1 },
            4 => match start { Some(i) => i + 1, _ => 0 },
            3 => match start { Some(i) => i - 1, _ => 0 },
            7 => 0,
            8 => n - 1,
            _ => -1,
        };
        if next >= 0 && next < n { Some(next + 1) } else { None }
    }).flatten();
    unsafe {
        *out = match id {
            Some(v) => Variant::i4(v),
            None => return S_FALSE,
        };
    }
    S_OK
}

unsafe extern "system" fn acc_hit_test(_obj: *mut AccObj, x: i32, y: i32, out: *mut Variant) -> i32 {
    if out.is_null() { return E_INVALIDARG; }
    let result = crate::with_ui_ref(|u| {
        let hwnd = u.hwnd;
        if hwnd.0.is_null() { return None; }
        let scale = u.dpi_scale.max(0.1);
        let mut origin = POINT { x: 0, y: 0 };
        if !unsafe { ClientToScreen(hwnd, &mut origin).as_bool() } { return None; }
        let lx = (x - origin.x) as f32 / scale;
        let ly = (y - origin.y) as f32 / scale;
        let access = accessible_hits(&u.state.hits);
        for (pos, raw) in access.iter().enumerate().rev() {
            if let Some(h) = u.state.hits.get(*raw) {
                if h.rect.contains(lx, ly) {
                    return Some(pos as i32 + 1);
                }
            }
        }
        // Inside the window itself is the root object (child id 0).
        let mut rc = RECT::default();
        if unsafe { GetClientRect(hwnd, &mut rc) }.is_ok() {
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            if x >= origin.x && y >= origin.y && x < origin.x + w && y < origin.y + h {
                return Some(0);
            }
        }
        None
    }).flatten();
    unsafe {
        *out = match result {
            Some(id) => Variant::i4(id),
            None => return S_FALSE,
        };
    }
    S_OK
}

unsafe extern "system" fn acc_do_default_action(_obj: *mut AccObj, var_child: Variant) -> i32 {
    let raw = crate::with_ui_ref(|u| match target_raw(&u.state, &var_child, true) { Some(Some(r)) => Some(r), _ => None }).flatten();
    let Some(raw) = raw else { return S_FALSE; };
    crate::with_ui(|u| u.accessible_activate_raw(raw));
    S_OK
}

unsafe extern "system" fn acc_put_name(_obj: *mut AccObj, _var: Variant, _name: *mut u16) -> i32 { E_NOTIMPL }

unsafe extern "system" fn acc_put_value(_obj: *mut AccObj, _var_child: Variant, _value: *mut u16) -> i32 {
    E_NOTIMPL
}
