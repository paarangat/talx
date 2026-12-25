//! Which app is in front, which apps are running, and what people call them.

use super::os::{Com, Owned, narrow, take_com_string, wide};
use super::rules;
use parking_lot::Mutex;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use talx_core::AppRef;
use windows::Win32::Foundation::{E_ACCESSDENIED, ERROR_SUCCESS, HANDLE, HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
    TOKEN_QUERY, TokenIntegrityLevel,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GUITHREADINFO, GW_OWNER, GWL_EXSTYLE, GetClassNameW,
    GetForegroundWindow, GetGUIThreadInfo, GetWindow, GetWindowLongPtrW, GetWindowThreadProcessId,
    InternalGetWindowText, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, HRESULT, PCWSTR, PWSTR, w};

/// The window that gets the text.
pub struct Target {
    pub window: HWND,
    /// Lower case; empty when Windows does not tell.
    pub exe: String,
    pub class: String,
    /// The app, and the process that holds the keyboard focus. They differ for Store apps and for
    /// apps that show a web view.
    pub processes: Vec<u32>,
}

impl Target {
    pub fn is_terminal(&self) -> bool {
        rules::is_terminal(&self.exe, &self.class)
    }

    /// Whether this is the app collecting what we offer, and not a clipboard manager. An app may
    /// ask without saying who it is; just after our shortcut that is still the most likely one.
    pub fn is_reader(&self, process: Option<u32>) -> bool {
        // Teams and Outlook show a web page whose clipboard is handled by another process.
        const WEB_VIEW: &str = "msedgewebview2.exe";
        process.is_none_or(|p| {
            self.processes.contains(&p)
                || exe_path(p).is_some_and(|path| exe_name(&path) == WEB_VIEW)
        })
    }

    pub fn is_in_front(&self) -> bool {
        foreground() == Some(self.window)
    }
}

pub fn frontmost_app() -> Option<AppRef> {
    let window = foreground()?;
    let process = app_process(window)?;
    if process == own_process() {
        return None;
    }
    app_ref(process)
}

pub fn target() -> Option<Target> {
    let window = foreground()?;
    let app = app_process(window)?;
    let path = exe_path(app).unwrap_or_default();
    let mut processes = vec![app];
    processes.extend(focused_process(window).filter(|p| *p != app));
    Some(Target {
        window,
        exe: exe_name(&path),
        class: class_name(window),
        processes,
    })
}

pub fn running_apps() -> Vec<AppRef> {
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: `collect_window` treats the argument as the `Vec` passed here, and only during
    // this call.
    let _ = unsafe { EnumWindows(Some(collect_window), LPARAM(&raw mut windows as isize)) };
    let mut apps = BTreeMap::new();
    for window in windows.into_iter().filter(|w| is_app_window(*w)) {
        let Some(process) = app_process(window).filter(|p| *p != own_process()) else {
            continue;
        };
        if let Some(app) = app_ref(process) {
            if !rules::is_shell_part(&app.id, &class_name(window)) {
                apps.insert(app.id.clone(), app);
            }
        }
    }
    let mut apps: Vec<AppRef> = apps.into_values().collect();
    apps.sort_by_key(|a| a.name.to_lowercase());
    apps
}

/// Windows throws away keys sent to a program that runs with more rights than ours, and does not
/// say so. When the levels cannot be read we try anyway.
///
/// Adapted from Handy (https://github.com/cjpais/Handy), MIT, Copyright (c) 2025 CJ Pais.
pub fn refuses_our_keys(target: &Target) -> bool {
    let Some(process) = target.processes.first() else {
        return false;
    };
    // SAFETY: the pseudo handle of our own process is always valid and is not to be closed.
    let ours = integrity(unsafe { GetCurrentProcess() });
    match (open(*process).and_then(|p| integrity(p.0)), ours) {
        (Ok(theirs), Ok(ours)) => theirs > ours,
        (Err(e), _) => e == E_ACCESSDENIED,
        _ => false,
    }
}

pub fn window_process(window: HWND) -> Option<u32> {
    let mut process = 0;
    // SAFETY: `process` outlives the call; a stale window only makes it return 0.
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    (thread != 0 && process != 0).then_some(process)
}

fn foreground() -> Option<HWND> {
    // SAFETY: takes nothing.
    let window = unsafe { GetForegroundWindow() };
    (!window.is_invalid()).then_some(window)
}

fn own_process() -> u32 {
    // SAFETY: takes nothing.
    unsafe { GetCurrentProcessId() }
}

/// Store apps live in a frame that belongs to Windows; the app itself is a child window.
fn app_process(window: HWND) -> Option<u32> {
    let frame = window_process(window)?;
    let path = exe_path(frame).unwrap_or_default();
    if exe_name(&path) != "applicationframehost.exe" {
        return Some(frame);
    }
    let mut search = Inside { frame, app: None };
    // SAFETY: `find_app` treats the argument as the `Inside` passed here, only during this call.
    let _ = unsafe {
        EnumChildWindows(
            Some(window),
            Some(find_app),
            LPARAM(&raw mut search as isize),
        )
    };
    search.app.or(Some(frame))
}

struct Inside {
    frame: u32,
    app: Option<u32>,
}

unsafe extern "system" fn find_app(window: HWND, search: LPARAM) -> BOOL {
    // SAFETY: `app_process` passes a live `Inside` that nothing else uses meanwhile.
    let search = unsafe { &mut *(search.0 as *mut Inside) };
    search.app = window_process(window).filter(|p| *p != search.frame);
    BOOL::from(search.app.is_none())
}

unsafe extern "system" fn collect_window(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `running_apps` passes a live `Vec` that nothing else uses meanwhile.
    unsafe { &mut *(list.0 as *mut Vec<HWND>) }.push(window);
    BOOL::from(true)
}

fn focused_process(window: HWND) -> Option<u32> {
    let mut info = GUITHREADINFO {
        cbSize: size_of::<GUITHREADINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` says its own size and outlives the call.
    unsafe {
        let thread = GetWindowThreadProcessId(window, None);
        GetGUIThreadInfo(thread, &mut info).ok()?;
    }
    window_process(info.hwndFocus)
}

/// A window you could switch to: visible, with a title, not a palette, not a sleeping Store app.
fn is_app_window(window: HWND) -> bool {
    let mut title = [0u16; 2];
    let mut cloaked = 0u32;
    // SAFETY: every pointer is to a local that outlives its call. The title is read from Windows'
    // own copy, so an app that hangs cannot hold us up; only whether there is one matters.
    unsafe {
        let _ = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        );
        IsWindowVisible(window).as_bool()
            && GetWindow(window, GW_OWNER).map_or(true, |owner| owner.is_invalid())
            && GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
            && InternalGetWindowText(window, &mut title) > 0
            // Windows on another virtual desktop are cloaked too, and those do count.
            && (cloaked == 0 || class_name(window) != "ApplicationFrameWindow")
    }
}

fn class_name(window: HWND) -> String {
    let mut buffer = [0u16; 128];
    // SAFETY: writes at most the length of the buffer.
    let length = unsafe { GetClassNameW(window, &mut buffer) };
    narrow(&buffer[..length.max(0) as usize])
}

fn exe_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn open(process: u32) -> Result<Owned, HRESULT> {
    // SAFETY: asks for the weakest right there is; the handle is closed by its guard.
    unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) }
        .map(Owned)
        .map_err(|e| e.code())
}

fn exe_path(process: u32) -> Option<String> {
    let handle = open(process).ok()?;
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: `length` says how much room the buffer has.
    unsafe {
        let buffer = PWSTR(buffer.as_mut_ptr());
        QueryFullProcessImageNameW(handle.0, PROCESS_NAME_WIN32, buffer, &mut length).ok()?;
    }
    Some(narrow(&buffer[..length as usize]))
}

/// Reading a name means opening files, so each app is asked once.
fn app_ref(process: u32) -> Option<AppRef> {
    static NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    let path = exe_path(process)?;
    let id = exe_name(&path);
    if let Some(name) = NAMES.lock().as_ref().and_then(|names| names.get(&path)) {
        return Some(AppRef {
            id,
            name: name.clone(),
        });
    }
    let name = store_name(process).unwrap_or_else(|| {
        let [description, product] = version_info(&path).unwrap_or_default();
        rules::friendly_name(&description, &product, &id)
    });
    NAMES
        .lock()
        .get_or_insert_default()
        .insert(path, name.clone());
    Some(AppRef { id, name })
}

/// The name in the Start menu, for apps that came as a package.
fn store_name(process: u32) -> Option<String> {
    let handle = open(process).ok()?;
    let mut buffer = [0u16; 256];
    let mut length = buffer.len() as u32;
    // SAFETY: `length` says how much room the buffer has.
    let answer = unsafe {
        let buffer = Some(PWSTR(buffer.as_mut_ptr()));
        GetApplicationUserModelId(handle.0, &mut length, buffer)
    };
    if answer != ERROR_SUCCESS {
        return None;
    }
    let _com = Com::start_for_shell();
    let path = wide(&format!("shell:AppsFolder\\{}", narrow(&buffer)));
    // SAFETY: `path` is NUL-terminated and outlives the calls.
    let name = unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None).ok()?;
        item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?
    };
    Some(take_com_string(name)).filter(|n| !n.is_empty())
}

/// File description and product name, in the first language the file has.
fn version_info(path: &str) -> Option<[String; 2]> {
    let path = wide(path);
    let path = PCWSTR(path.as_ptr());
    // SAFETY: `path` is NUL-terminated; `data` has the size Windows asked for and outlives every
    // pointer into it, because the text is copied before returning.
    unsafe {
        let size = GetFileVersionInfoSizeW(path, None);
        if size == 0 {
            return None;
        }
        // Words, so that what Windows writes is aligned.
        let mut data = vec![0u32; (size as usize).div_ceil(4)];
        GetFileVersionInfoW(path, None, size, data.as_mut_ptr().cast()).ok()?;
        let block = data.as_ptr().cast();
        let query = |key: PCWSTR| {
            let mut value = std::ptr::null_mut();
            let mut length = 0u32;
            let found = VerQueryValueW(block, key, &mut value, &mut length).as_bool();
            (found && !value.is_null() && length > 0).then_some((value, length as usize))
        };
        let (language, bytes) = query(w!("\\VarFileInfo\\Translation"))?;
        if bytes < 4 {
            return None;
        }
        let language = std::slice::from_raw_parts(language.cast::<u16>(), 2);
        let read = |field: &str| {
            let key = format!(
                "\\StringFileInfo\\{:04x}{:04x}\\{field}",
                language[0], language[1]
            );
            query(PCWSTR(wide(&key).as_ptr())).map_or_else(String::new, |(text, units)| {
                narrow(std::slice::from_raw_parts(text.cast::<u16>(), units))
            })
        };
        Some([read("FileDescription"), read("ProductName")])
    }
}

/// 0x2000 for a normal program, 0x3000 for "Run as administrator".
fn integrity(process: HANDLE) -> Result<u32, HRESULT> {
    // A TOKEN_MANDATORY_LABEL and the at most 68 bytes it points to; u64 keeps it aligned.
    let mut buffer = [0u64; 16];
    // SAFETY: `process` is open for the length of the call, the token is closed by its guard, and
    // the pointers inside the answer point into `buffer`, which outlives their use.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(process, TOKEN_QUERY, &mut token).map_err(|e| e.code())?;
        let token = Owned(token);
        let size = size_of_val(&buffer) as u32;
        let into = Some(buffer.as_mut_ptr().cast());
        GetTokenInformation(token.0, TokenIntegrityLevel, into, size, &mut 0)
            .map_err(|e| e.code())?;
        let label = (*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
        let parts = u32::from(*GetSidSubAuthorityCount(label));
        Ok(*GetSidSubAuthority(label, parts.saturating_sub(1)))
    }
}
