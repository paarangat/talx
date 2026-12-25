//! What this Mac is called and which macOS it runs.

use super::rules;
use objc2_core_foundation::{CFRetained, CFString};
use std::ffi::{c_char, c_int, c_void};
use std::ptr::{null, null_mut, NonNull};
use std::sync::OnceLock;

extern "C" {
    fn sysctlbyname(
        name: *const c_char,
        value: *mut c_void,
        size: *mut usize,
        new_value: *mut c_void,
        new_size: usize,
    ) -> c_int;
}

#[link(name = "SystemConfiguration", kind = "framework")]
extern "C" {
    fn SCDynamicStoreCopyComputerName(store: *const c_void, encoding: *mut u32) -> *mut CFString;
}

/// The kernel tells the real version. Other sources give programs built for older systems an
/// older number.
fn version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(|| {
        let mut buffer = [0u8; 32];
        let mut size = buffer.len();
        // SAFETY: the name ends with a zero byte, and `size` is the room in `buffer`.
        let status = unsafe {
            sysctlbyname(
                c"kern.osproductversion".as_ptr(),
                buffer.as_mut_ptr().cast(),
                &mut size,
                null_mut(),
                0,
            )
        };
        if status != 0 {
            return String::new();
        }
        let text = buffer.split(|&byte| byte == 0).next().unwrap_or_default();
        String::from_utf8_lossy(text).into_owned()
    })
}

pub fn system_name() -> String {
    format!("macOS {}", version()).trim_end().to_owned()
}

pub fn new_paste_permission() -> bool {
    rules::version(version()).is_some_and(rules::has_app_choice)
}

/// The name from System Settings, like "Anna's MacBook".
pub fn computer_name() -> String {
    // SAFETY: both arguments may be null. The result is ours to release.
    let name = unsafe {
        NonNull::new(SCDynamicStoreCopyComputerName(null(), null_mut()))
            .map(|name| CFRetained::from_raw(name))
    };
    let name = name
        .map(|name| name.to_string())
        .filter(|name| !name.trim().is_empty());
    name.unwrap_or_else(|| "Mac".into())
}
