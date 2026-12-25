//! What is on the clipboard: reading it, keeping it safe during a paste, and replacing it.

use super::os::narrow;
use super::rules;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardFormatNameW,
    GetClipboardOwner, GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::WindowsAndMessaging::IsHungAppWindow;

pub const UNICODE_TEXT: u32 = 13;
/// A bitmap, and a bitmap with transparency. Windows makes each from the other.
const BITMAPS: [u32; 2] = [8, 17];
const FILES: u32 = 15;

/// Another app is often looking at the clipboard at the very moment we want it.
const ATTEMPTS: u32 = 20;
const BETWEEN_ATTEMPTS: Duration = Duration::from_millis(10);

/// Keeping more than this would be felt. A copied photo of 24 megapixels just fits.
const MOST_BYTES: usize = 96 << 20;
/// Excel draws every format it offers when asked. After this long, only what matters most.
const MOST_TIME: Duration = Duration::from_millis(400);

/// The clipboard, closed again when dropped.
struct Open;

impl Open {
    fn by(window: Option<HWND>) -> Option<Self> {
        for attempt in 0..ATTEMPTS {
            if attempt > 0 {
                std::thread::sleep(BETWEEN_ATTEMPTS);
            }
            // SAFETY: a stale window makes the call fail; `Open` closes what was opened.
            if unsafe { OpenClipboard(window) }.is_ok() {
                return Some(Self);
            }
        }
        None
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: opened by this thread in `Open::by`.
        let _ = unsafe { CloseClipboard() };
    }
}

/// Everything that was on the clipboard, format by format.
pub struct Snapshot(Vec<(u32, Vec<u8>)>);

pub fn copy(text: &str) -> bool {
    let Some(_open) = Open::by(None) else {
        return false;
    };
    empty() && put(UNICODE_TEXT, &text_bytes(text))
}

pub fn text() -> Option<String> {
    let _open = Open::by(None)?;
    if is_owner_stuck() {
        return None;
    }
    let bytes = read(UNICODE_TEXT, MOST_BYTES)?;
    let units: Vec<u16> = bytes.as_chunks().0.iter().map(|b| u16::from_ne_bytes(*b)).collect();
    Some(rules::from_app(&narrow(&units)))
}

pub fn keep() -> Option<Snapshot> {
    let open = Open::by(None)?;
    Some(snapshot(&open))
}

/// Announces text without handing it over: Windows asks `window` for it when an app pastes.
/// Returns what was there before, or `None` when the clipboard is not to be had.
pub fn offer(window: HWND) -> Option<Snapshot> {
    let open = Open::by(Some(window))?;
    let old = snapshot(&open);
    if !empty() {
        return None;
    }
    // SAFETY: no handle means "ask me later". The answer is empty then, also when it worked, so we
    // look whether the format is there instead.
    let announced = unsafe {
        let _ = SetClipboardData(UNICODE_TEXT, None);
        IsClipboardFormatAvailable(UNICODE_TEXT).is_ok()
    };
    if !announced {
        // Emptied once more so that `window` hears its text is no longer wanted.
        if empty() {
            put_back(&old);
        }
        return None;
    }
    mark_private();
    Some(old)
}

pub fn restore(window: Option<HWND>, old: &Snapshot) -> bool {
    let Some(_open) = Open::by(window) else {
        return false;
    };
    empty() && put_back(old)
}

/// Bytes for `UNICODE_TEXT`, including the NUL at the end.
pub fn text_bytes(text: &str) -> Vec<u8> {
    let text = rules::to_clipboard(text);
    text.encode_utf16().chain(Some(0)).flat_map(u16::to_ne_bytes).collect()
}

/// The last call for text that was announced and never collected.
pub fn hand_over_for_good(window: HWND, text: &[u8]) {
    // SAFETY: takes nothing.
    let is_ours = || unsafe { GetClipboardOwner() }.is_ok_and(|owner| owner == window);
    if let Some(_open) = Open::by(Some(window)) {
        if is_ours() {
            put(UNICODE_TEXT, text);
        }
    }
}

/// Changes whenever anything on the clipboard does.
pub fn change_count() -> u32 {
    // SAFETY: takes nothing.
    unsafe { GetClipboardSequenceNumber() }
}

/// The clipboard has to be open, or this has to be the answer to `WM_RENDERFORMAT`.
pub fn put(format: u32, data: &[u8]) -> bool {
    // SAFETY: the block is at least as long as `data` and is locked while we write. Windows owns
    // it once `SetClipboardData` succeeds; until then it is ours to free.
    unsafe {
        let Ok(block) = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1)) else {
            return false;
        };
        let into = GlobalLock(block);
        if !into.is_null() {
            into.cast::<u8>().copy_from_nonoverlapping(data.as_ptr(), data.len());
            // Reports an error when the count reaches zero, which is what we want.
            let _ = GlobalUnlock(block);
            if SetClipboardData(format, Some(HANDLE(block.0))).is_ok() {
                return true;
            }
        }
        let _ = GlobalFree(Some(block));
        false
    }
}

fn empty() -> bool {
    // SAFETY: only called with the clipboard open.
    unsafe { EmptyClipboard() }.is_ok()
}

fn put_back(old: &Snapshot) -> bool {
    if old.0.is_empty() {
        return true;
    }
    // The clipboard history has seen all this before.
    mark_private();
    old.0.iter().fold(true, |all, (format, data)| put(*format, data) && all)
}

/// Asks clipboard managers, the Windows clipboard history and its cloud copy to look away.
fn mark_private() {
    for name in [
        w!("ExcludeClipboardContentFromMonitorProcessing"),
        w!("CanIncludeInClipboardHistory"),
        w!("CanUploadToCloudClipboard"),
    ] {
        put(register(name), &0u32.to_ne_bytes());
    }
}

fn register(name: PCWSTR) -> u32 {
    // SAFETY: only called with literals.
    unsafe { RegisterClipboardFormatW(name) }
}

fn snapshot(_open: &Open) -> Snapshot {
    let mut kept: Vec<(u32, Vec<u8>)> = Vec::new();
    if is_owner_stuck() {
        return Snapshot(kept);
    }
    let start = Instant::now();
    let mut room = MOST_BYTES;
    let mut format = 0;
    loop {
        // SAFETY: the clipboard is open, as `_open` shows.
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            return Snapshot(kept);
        }
        let is_bitmap = BITMAPS.contains(&format);
        let matters = is_bitmap || format == UNICODE_TEXT || format == FILES;
        let is_repeat = is_bitmap && kept.iter().any(|(f, _)| BITMAPS.contains(f));
        let is_late = !matters && start.elapsed() > MOST_TIME;
        if is_repeat || is_late || !rules::can_keep_format(format, &format_name(format)) {
            continue;
        }
        if let Some(data) = read(format, room) {
            room -= data.len();
            kept.push((format, data));
        }
    }
}

/// Reading from an app that hangs would make us hang.
fn is_owner_stuck() -> bool {
    // SAFETY: takes nothing, or a window that may be stale.
    unsafe { GetClipboardOwner().is_ok_and(|owner| IsHungAppWindow(owner).as_bool()) }
}

/// Empty for the formats that Windows itself defines.
fn format_name(format: u32) -> String {
    let mut buffer = [0u16; 128];
    // SAFETY: writes at most the length of the buffer.
    let length = unsafe { GetClipboardFormatNameW(format, &mut buffer) };
    narrow(&buffer[..length.max(0) as usize])
}

/// Only for formats that are plain memory, see `rules::can_keep_format`.
fn read(format: u32, most: usize) -> Option<Vec<u8>> {
    // SAFETY: called with the clipboard open, so the block stays valid until we have copied it. A
    // handle that is not memory has size zero and is not touched.
    unsafe {
        let block = HGLOBAL(GetClipboardData(format).ok()?.0);
        let size = GlobalSize(block);
        if size == 0 || size > most {
            return None;
        }
        let from = GlobalLock(block);
        if from.is_null() {
            return None;
        }
        let data = std::slice::from_raw_parts(from.cast::<u8>(), size).to_vec();
        let _ = GlobalUnlock(block);
        Some(data)
    }
}
