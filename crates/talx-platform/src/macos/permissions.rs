//! What macOS allows Talx to do, asking for it, and the way to the settings.

use super::{access, machine};
use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2::runtime::Bool;
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_core_graphics::{CGPreflightListenEventAccess, CGRequestListenEventAccess};
use std::process::Command;
use std::time::Duration;
use talx_core::types::{MicAccess, Permissions, SystemPane, TypeAccess};

/// `kIOHIDRequestTypeListenEvent`
const LISTEN: u32 = 1;
const GRANTED: u32 = 0;
const DENIED: u32 = 1;

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOHIDCheckAccess(request: u32) -> u32;
}

pub fn permissions() -> Permissions {
    autoreleasepool(|_| Permissions {
        microphone: microphone(),
        typing: access::current(),
        key_listening: may_listen(),
    })
}

/// Whether Talx may see that a key was pressed in another app. The two questions are answered by
/// different parts of macOS, and the first one can lag behind right after the user said yes.
pub fn may_listen() -> bool {
    CGPreflightListenEventAccess() || listening() == GRANTED
}

fn listening() -> u32 {
    // SAFETY: takes a plain number and only reads the state for this process.
    unsafe { IOHIDCheckAccess(LISTEN) }
}

fn microphone() -> MicAccess {
    // SAFETY: a constant string of the framework.
    let Some(audio) = (unsafe { AVMediaTypeAudio }) else {
        return MicAccess::Denied;
    };
    // SAFETY: only asked for audio, which is one of the two kinds the method accepts.
    match unsafe { AVCaptureDevice::authorizationStatusForMediaType(audio) } {
        AVAuthorizationStatus::Authorized => MicAccess::Granted,
        AVAuthorizationStatus::NotDetermined => MicAccess::NotAsked,
        _ => MicAccess::Denied,
    }
}

/// Shows the question of macOS if there is one, and otherwise the place in the settings: macOS
/// asks only once.
pub fn request_permission(pane: SystemPane) {
    autoreleasepool(|_| match pane {
        SystemPane::Microphone if microphone() == MicAccess::NotAsked => ask_for_microphone(),
        SystemPane::Typing if access::current() == TypeAccess::None => {
            access::ask();
            // Since 27.3 it takes a moment until Talx shows up in the list behind the "+".
            let listed_after = if machine::new_paste_permission() {
                2
            } else {
                0
            };
            open_later(SystemPane::Typing, Duration::from_secs(listed_after));
        }
        SystemPane::KeyListening if listening() != DENIED && !may_listen() => {
            CGRequestListenEventAccess();
        }
        pane => open_pane(pane),
    });
}

fn ask_for_microphone() {
    // SAFETY: a constant string of the framework.
    let Some(audio) = (unsafe { AVMediaTypeAudio }) else {
        return;
    };
    // The app asks again how it stands, so the answer itself is not needed.
    let answered = RcBlock::new(|_granted: Bool| {});
    // SAFETY: only asked for audio, and the block touches nothing.
    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &answered) };
}

pub fn open_pane(pane: SystemPane) {
    open_later(pane, Duration::ZERO);
}

/// On a thread of its own, which also waits for `open` to end so that no dead process is left.
fn open_later(pane: SystemPane, delay: Duration) {
    let link = match pane {
        SystemPane::Microphone => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
        }
        // Since 27.3 this leads to the pane that replaced it.
        SystemPane::Typing => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        }
        SystemPane::KeyListening => {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"
        }
        SystemPane::Keyboard => "x-apple.systempreferences:com.apple.Keyboard-Settings.extension",
    };
    let opened = std::thread::Builder::new()
        .name("talx-settings".into())
        .spawn(move || {
            std::thread::sleep(delay);
            if let Err(error) = Command::new("/usr/bin/open").arg(link).status() {
                log::warn!("could not open System Settings: {error}");
            }
        });
    if let Err(error) = opened {
        log::warn!("could not open System Settings: {error}");
    }
}
