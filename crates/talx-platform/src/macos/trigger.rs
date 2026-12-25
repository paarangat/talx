//! Watches for single-key triggers like Right Option or a mouse button.
//!
//! macOS shows Talx a copy of what is pressed. It can neither hold up nor change anything, so a
//! hanging Talx never blocks the keyboard. Which other key was pressed is not even looked at.

use super::{permissions, rules};
use crate::trigger::{Handle, Raw, Sink, Source, TriggerKey};
use objc2_core_foundation::{kCFRunLoopCommonModes, CFMachPort, CFRetained, CFRunLoop};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType,
};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, OnceLock};

/// Something of CoreFoundation that is used from two threads.
struct Shared<T>(CFRetained<T>);

// SAFETY: only used for run loops and mach ports, and only to stop, switch and release them.
// CoreFoundation and the window server allow each of these from any thread.
unsafe impl<T> Send for Shared<T> {}
// SAFETY: as above.
unsafe impl<T> Sync for Shared<T> {}

struct Listener {
    sink: Sink,
    in_use: AtomicBool,
    tap: OnceLock<Shared<CFMachPort>>,
    run_loop: OnceLock<Shared<CFRunLoop>>,
}

impl Listener {
    fn switch(&self, on: bool) {
        if let Some(tap) = self.tap.get() {
            CGEvent::tap_enable(&tap.0, on);
        }
    }

    fn heard(&self, kind: CGEventType, event: &CGEvent) {
        let field = |field| CGEvent::integer_value_field(Some(event), field);
        match kind {
            CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
                self.sink.send(Raw::Lost);
                // Also sent when Talx itself switched it off. This is the only place that may
                // switch it on again: asking macOS about it regularly has crashed Macs.
                if self.in_use.load(SeqCst) {
                    self.switch(true);
                }
            }
            // What Talx presses itself, for example to paste.
            _ if field(CGEventField::EventSourceUnixProcessID) == i64::from(std::process::id()) => {
            }
            CGEventType::FlagsChanged => {
                let key = field(CGEventField::KeyboardEventKeycode);
                if let Some(raw) = rules::modifier_change(key, CGEvent::flags(Some(event)).0) {
                    self.sink.send(raw);
                }
            }
            CGEventType::KeyDown => self.sink.send(Raw::Other),
            CGEventType::OtherMouseDown | CGEventType::OtherMouseUp => {
                let button = field(CGEventField::MouseEventButtonNumber);
                if let Some(key) = rules::mouse_button(button) {
                    let down = kind == CGEventType::OtherMouseDown;
                    self.sink
                        .send(if down { Raw::Down(key) } else { Raw::Up(key) });
                }
            }
            _ => {}
        }
    }
}

/// Called by macOS on the listening thread for each press.
unsafe extern "C-unwind" fn on_event(
    _proxy: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    listener: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: this is the listener given to `tap_create`. The listening thread owns it and only
    // lets go after its run loop, which makes these calls, has ended.
    let listener = unsafe { &*listener.cast::<Listener>() };
    // SAFETY: macOS keeps the event alive during this call.
    listener.heard(kind, unsafe { event.as_ref() });
    event.as_ptr()
}

pub fn trigger_source(sink: Sink) -> Option<Handle> {
    if !permissions::may_listen() {
        return None;
    }
    let listener = Arc::new(Listener {
        sink,
        in_use: AtomicBool::new(false),
        tap: OnceLock::new(),
        run_loop: OnceLock::new(),
    });
    let events = [
        CGEventType::FlagsChanged,
        CGEventType::KeyDown,
        CGEventType::OtherMouseDown,
        CGEventType::OtherMouseUp,
    ];
    let mask = events.iter().fold(0, |mask, kind| mask | 1u64 << kind.0);
    // SAFETY: `on_event` has the right signature, and the listener outlives the tap: see there.
    let tap = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            mask,
            Some(on_event),
            Arc::as_ptr(&listener).cast_mut().cast(),
        )
    }?;
    // It starts switched on. Nothing is listened to before there is a trigger to listen for.
    CGEvent::tap_enable(&tap, false);
    let _ = listener.tap.set(Shared(tap));
    // Dropping this from here on ends the tap, also when the thread does not start.
    let running = Running(listener.clone());
    std::thread::Builder::new()
        .name("talx-trigger-tap".into())
        .spawn(move || listen(&listener))
        .ok()?;
    Some(Box::new(running))
}

fn listen(listener: &Listener) {
    let (Some(tap), Some(run_loop)) = (listener.tap.get(), CFRunLoop::current()) else {
        return;
    };
    // There is none if `Running` was dropped before this thread got here.
    let Some(source) = CFMachPort::new_run_loop_source(None, Some(&tap.0), 0) else {
        return;
    };
    // SAFETY: a constant string of the framework.
    run_loop.add_source(Some(&source), unsafe { kCFRunLoopCommonModes });
    let _ = listener.run_loop.set(Shared(run_loop));
    // Returns once `Running` is dropped, at once if that has already happened: an invalid tap is
    // no longer a source, and a run loop without sources ends.
    CFRunLoop::run();
}

struct Running(Arc<Listener>);

impl Source for Running {
    fn watch(&self, keys: &[TriggerKey]) {
        self.0.in_use.store(!keys.is_empty(), SeqCst);
        self.0.switch(!keys.is_empty());
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.in_use.store(false, SeqCst);
        self.0.switch(false);
        if let Some(tap) = self.0.tap.get() {
            tap.0.invalidate();
        }
        if let Some(run_loop) = self.0.run_loop.get() {
            run_loop.0.stop();
        }
    }
}
