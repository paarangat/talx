//! The clipboard and the keyboard layout may only be used on the main thread.

use objc2::rc::autoreleasepool;
use objc2::MainThreadMarker;
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::sync::mpsc::sync_channel;
use std::sync::Arc;
use std::time::Duration;

const WAITING: u8 = 0;
const STARTED: u8 = 1;
const ABANDONED: u8 = 2;

pub fn is_current() -> bool {
    MainThreadMarker::new().is_some()
}

/// Runs `f` on the main thread, from any thread. `None` means that it did not run and never will:
/// a clipboard change that comes seconds late would hit something the user copied since.
pub fn run<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    if is_current() {
        return Some(autoreleasepool(|_| f()));
    }
    let state = Arc::new(AtomicU8::new(WAITING));
    let (tx, rx) = sync_channel(1);
    let theirs = state.clone();
    crate::on_main(move || {
        if theirs
            .compare_exchange(WAITING, STARTED, SeqCst, SeqCst)
            .is_ok()
        {
            let _ = tx.send(autoreleasepool(|_| f()));
        }
    });
    if state
        .compare_exchange(WAITING, ABANDONED, SeqCst, SeqCst)
        .is_ok()
    {
        log::warn!("the main thread is busy, gave up waiting for it");
        return None;
    }
    // It has started. Usually it is long done; reading a huge clipboard may take a moment more.
    rx.recv_timeout(Duration::from_secs(10)).ok()
}
