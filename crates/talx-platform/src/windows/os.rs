//! Guards and small conversions shared by the Windows modules.

use std::sync::mpsc::{Receiver, sync_channel};
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::core::PWSTR;

/// A kernel handle that closes itself.
pub struct Owned(pub HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: only built from handles that a call has just handed to us.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// COM on this thread, for as long as the guard lives.
pub struct Com {
    ours: bool,
}

impl Com {
    pub fn start() -> Self {
        // SAFETY: balanced by the uninitialize in `drop` when it succeeds. When the thread already
        // uses COM in another mode it fails and changes nothing; COM works all the same.
        Self {
            ours: unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok(),
        }
    }

    /// The mode the Windows shell asks for.
    pub fn start_for_shell() -> Self {
        // SAFETY: as above.
        Self {
            ours: unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok(),
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.ours {
            // SAFETY: balances the successful initialize on this same thread; the guard holds no
            // thread-crossing state and never leaves the function that made it.
            unsafe { CoUninitialize() };
        }
    }
}

/// Runs `f` on a thread of its own. When it asks something of an app that hangs, that costs us a
/// thread and not Talx.
pub fn on_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<Receiver<T>> {
    let (tx, rx) = sync_channel(1);
    let work = move || {
        let _ = tx.send(f());
    };
    std::thread::Builder::new()
        .name("talx-app".into())
        .spawn(work)
        .ok()?;
    Some(rx)
}

pub fn within<T: Send + 'static>(
    max: Duration,
    f: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    on_thread(f)?.recv_timeout(max).ok()
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// Text up to the first NUL.
pub fn narrow(units: &[u16]) -> String {
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// Takes over a string that COM allocated.
pub fn take_com_string(raw: PWSTR) -> String {
    if raw.is_null() {
        return String::new();
    }
    // SAFETY: COM returned a NUL-terminated string that is ours to free, once, after copying it.
    unsafe {
        let text = String::from_utf16_lossy(raw.as_wide());
        CoTaskMemFree(Some(raw.0.cast()));
        text
    }
}
