//! What Windows says about itself and what it lets us do.

use super::os::{Com, narrow, wide};
use super::rules;
use std::path::Path;
use talx_core::{Permissions, SystemPane, TypeAccess};
use windows::Win32::System::SystemInformation::{
    ComputerNamePhysicalDnsHostname, GetComputerNameExW,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, PWSTR, w};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE};
use winreg::{HKEY, RegKey};

const MICROPHONE: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager and Settings write down which start-up apps are switched off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const APP: &str = "Talx";

/// Only the microphone has a switch. Windows needs no permission for keys and typing.
pub fn permissions() -> Permissions {
    let desktop_apps = format!(r"{MICROPHONE}\NonPackaged");
    let answers = [
        text_value(HKEY_LOCAL_MACHINE, MICROPHONE, "Value"),
        text_value(HKEY_CURRENT_USER, MICROPHONE, "Value"),
        text_value(HKEY_CURRENT_USER, &desktop_apps, "Value"),
    ];
    Permissions {
        microphone: rules::microphone(&answers),
        typing: TypeAccess::Full,
        key_listening: true,
    }
}

pub fn open_pane(pane: SystemPane) {
    let page = match pane {
        SystemPane::Microphone => "ms-settings:privacy-microphone",
        SystemPane::Keyboard => "ms-settings:easeofaccess-keyboard",
        // Always allowed on Windows, so there is no page.
        SystemPane::Typing | SystemPane::KeyListening => return,
    };
    let _com = Com::start_for_shell();
    let page = wide(page);
    // SAFETY: the strings are NUL-terminated and outlive the call.
    unsafe {
        let page = PCWSTR(page.as_ptr());
        ShellExecuteW(None, w!("open"), page, None, None, SW_SHOWNORMAL);
    }
}

pub fn system_name() -> String {
    const VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let value = |name| text_value(HKEY_LOCAL_MACHINE, VERSION, name).unwrap_or_default();
    rules::windows_name(
        &value("ProductName"),
        value("CurrentBuildNumber").parse().unwrap_or(0),
    )
}

pub fn computer_name() -> String {
    let mut buffer = [0u16; 256];
    let mut length = buffer.len() as u32;
    // SAFETY: `length` says how much room the buffer has.
    let found = unsafe {
        let buffer = Some(PWSTR(buffer.as_mut_ptr()));
        GetComputerNameExW(ComputerNamePhysicalDnsHostname, buffer, &mut length)
    };
    if found.is_ok() {
        narrow(&buffer)
    } else {
        "Windows PC".into()
    }
}

/// Returns whether Talx starts at login the way the user asked. Somebody who has switched it off
/// in Task Manager has to switch it on there; an app must not overrule that.
pub fn set_launch_at_login(on: bool, exe: &Path) -> bool {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    if on {
        let command = format!("\"{}\"", exe.display());
        let written = user
            .create_subkey(RUN)
            .and_then(|(run, _)| run.set_value(APP, &command));
        let approved = user
            .open_subkey(APPROVED)
            .and_then(|k| k.get_raw_value(APP));
        return written.is_ok() && !approved.is_ok_and(|v| rules::is_startup_disabled(&v.bytes));
    }
    // Switched off in Task Manager is off as well, but that note has to stay, or switching us on
    // here later would overrule the user after all.
    match user
        .open_subkey_with_flags(RUN, KEY_SET_VALUE)
        .and_then(|k| k.delete_value(APP))
    {
        Ok(()) => true,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

fn text_value(root: HKEY, key: &str, name: &str) -> Option<String> {
    RegKey::predef(root)
        .open_subkey(key)
        .ok()?
        .get_value(name)
        .ok()
}
