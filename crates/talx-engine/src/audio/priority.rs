//! A busy computer must not cost a word: sound waits two seconds at most before it is lost.

/// Lets the thread that calls this go before others.
pub(super) fn go_first() {
    #[cfg(target_os = "macos")]
    // SAFETY: only changes the calling thread.
    let done =
        unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0) == 0 };
    #[cfg(windows)]
    // SAFETY: only changes the calling thread.
    let done = unsafe {
        use windows::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
        };
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST).is_ok()
    };
    // Linux gives every thread its share in time, and does not let a normal app ask for more.
    #[cfg(target_os = "linux")]
    let done = true;
    if !done {
        log::warn!("sound does not go before other work");
    }
}
