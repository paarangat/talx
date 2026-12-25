//! Starting Talx at login.
//!
//! An installed app registers itself, so that the user finds it in System Settings under Login
//! Items. A program outside an app bundle cannot do that and gets a file for `launchd` instead.

use super::rules;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const LABEL: &str = "com.talx.app";

/// False when it did not work, or when the user has switched Talx off in System Settings.
/// That choice is theirs, so it is not worked around.
pub fn set_launch_at_login(on: bool, exe: &Path) -> bool {
    let exe = exe.to_string_lossy();
    if !on {
        let registered = rules::is_bundled(&exe);
        return (!registered || unregister()) & remove_agent();
    }
    if rules::is_temporary_copy(&exe) {
        log::warn!("not starting at login: Talx has to be moved to the Applications folder first");
        return false;
    }
    if rules::is_bundled(&exe) {
        match register() {
            SMAppServiceStatus::Enabled => return remove_agent(),
            SMAppServiceStatus::RequiresApproval => return false,
            status => log::warn!(
                "macOS did not register the login item (status {})",
                status.0
            ),
        }
    }
    write_agent(&exe)
}

fn register() -> SMAppServiceStatus {
    // SAFETY: plain calls without arguments; the class exists since macOS 13.
    unsafe {
        let service = SMAppService::mainAppService();
        if service.status() != SMAppServiceStatus::Enabled {
            if let Err(error) = service.registerAndReturnError() {
                log::warn!("registering the login item failed (code {})", error.code());
            }
        }
        service.status()
    }
}

fn unregister() -> bool {
    // SAFETY: as in `register`.
    unsafe {
        let service = SMAppService::mainAppService();
        let known = [
            SMAppServiceStatus::Enabled,
            SMAppServiceStatus::RequiresApproval,
        ];
        !known.contains(&service.status()) || service.unregisterAndReturnError().is_ok()
    }
}

fn agent_file() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(
        home.join("Library/LaunchAgents")
            .join(format!("{LABEL}.plist")),
    )
}

/// Takes effect at the next login. Loading it now would start a second Talx.
fn write_agent(exe: &str) -> bool {
    let Some(file) = agent_file() else {
        return false;
    };
    let written = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&file, rules::launch_agent(LABEL, exe)));
    if let Err(error) = &written {
        log::warn!("could not write the login file: {error}");
    }
    written.is_ok()
}

fn remove_agent() -> bool {
    let Some(file) = agent_file() else {
        return true;
    };
    std::fs::remove_file(file).map_or_else(|error| error.kind() == ErrorKind::NotFound, |()| true)
}
