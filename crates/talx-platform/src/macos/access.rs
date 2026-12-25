//! Whether macOS lets Talx press keys in other apps. Asked anew each time, because it can change
//! while Talx runs.
// The macOS 27.3 checks are adapted from Handy (https://github.com/cjpais/Handy), MIT,
// Copyright (c) 2025 CJ Pais.

use super::{machine, rules};
use objc2_application_services::{
    kAXTrustedCheckOptionPrompt, AXIsProcessTrusted, AXIsProcessTrustedWithOptions,
};
use objc2_core_foundation::{CFBoolean, CFBundle, CFDictionary, CFString, CFType};
use objc2_core_graphics::{CGEventTapLocation, CGRequestPostEventAccess};
use std::ffi::{c_char, c_void, CStr};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use talx_core::types::TypeAccess;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// While a password is being entered, no app may listen in, and pasting could put a dictation
/// into the password field.
pub fn secure_input() -> bool {
    // SAFETY: takes nothing and only reads a system-wide flag.
    unsafe { IsSecureEventInputEnabled() != 0 }
}

pub fn current() -> TypeAccess {
    // SAFETY: takes nothing and only reads whether this process is trusted.
    let trusted = unsafe { AXIsProcessTrusted() };
    let all_apps = if trusted { app_choice() } else { None };
    rules::classify(trusted, all_apps.map(|choice| is_trusted_with(choice.key, choice.all_apps)))
}

/// Where to post keys so that this app gets them. `None` when it would get nothing.
pub fn tap_for(bundle: Option<&str>) -> Option<CGEventTapLocation> {
    match current() {
        TypeAccess::Full => Some(CGEventTapLocation::HIDEventTap),
        // Keys posted at the HID tap are dropped here, even for the chosen apps.
        TypeAccess::Limited => {
            let app = CFString::from_str(bundle?);
            is_trusted_with(app_choice()?.key, &app).then_some(CGEventTapLocation::SessionEventTap)
        }
        TypeAccess::None => None,
    }
}

/// Asks macOS to offer Talx the permission. Before 27.3 that shows a dialog; since then it only
/// lists Talx under the "+" of the settings pane.
pub fn ask() {
    forget_older_talx();
    // SAFETY: a constant string of the framework, there on every supported system.
    let prompt = unsafe { kAXTrustedCheckOptionPrompt };
    is_trusted_with(prompt, CFBoolean::new(true));
    if machine::new_paste_permission() {
        CGRequestPostEventAccess();
    }
}

/// Without a developer certificate, macOS takes every new version of Talx for another app. The
/// switch of the version before stays in the list and still shows "on", but does nothing, and as
/// long as it is there macOS does not ask again. Only touches the entry of this very app.
fn forget_older_talx() {
    // A program that is not in an app bundle, like a test, has no entry of its own.
    let Some(id) = CFBundle::main_bundle().and_then(|bundle| bundle.identifier()) else {
        return;
    };
    let done = Command::new("/usr/bin/tccutil")
        .args(["reset", "Accessibility", &id.to_string()])
        .stdout(Stdio::null())
        .status();
    match done {
        Ok(status) if status.success() => {}
        Ok(status) => log::warn!("the old permission to type was not cleared: {status}"),
        Err(error) => log::warn!("the old permission to type was not cleared: {error}"),
    }
}

fn is_trusted_with(key: &CFString, value: &CFType) -> bool {
    let options = CFDictionary::<CFString, CFType>::from_slices(&[key], &[value]);
    // SAFETY: the dictionary holds the kinds of keys and values the function documents.
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) }
}

#[derive(Clone, Copy)]
struct AppChoice {
    key: &'static CFString,
    all_apps: &'static CFString,
}

// SAFETY: both are constant strings of a system framework: never changed, never freed.
unsafe impl Send for AppChoice {}
// SAFETY: as above.
unsafe impl Sync for AppChoice {}

/// The question "for this app" or "for all apps". New in macOS 27.3, so it is looked up at run
/// time: linking against it would keep Talx from starting on older systems.
fn app_choice() -> Option<AppChoice> {
    static CHOICE: OnceLock<Option<AppChoice>> = OnceLock::new();
    *CHOICE.get_or_init(|| {
        Some(AppChoice {
            key: string_constant(c"kAXTrustedCheckOptionTargetBundleIdentifier")?,
            all_apps: string_constant(c"kAXTrustedCheckTargetAllApplications")?,
        })
    })
}

fn string_constant(name: &CStr) -> Option<&'static CFString> {
    // `RTLD_DEFAULT`: search everything this process has loaded.
    let everywhere = -2isize as *mut c_void;
    // SAFETY: `name` ends with a zero byte. If the symbol exists, it is a global `CFStringRef` of
    // a framework that is never unloaded.
    unsafe { dlsym(everywhere, name.as_ptr()).cast::<*const CFString>().as_ref()?.as_ref() }
}
