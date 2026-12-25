//! The app in front, and the apps the user has open.

use super::main_thread;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
use talx_core::types::AppRef;

pub struct Front {
    pub pid: i32,
    pub bundle: Option<String>,
    pub name: String,
}

impl Front {
    pub fn is_talx(&self) -> bool {
        self.pid as u32 == std::process::id()
    }
}

pub fn front() -> Option<Front> {
    // Off the main thread the answer can be out of date.
    main_thread::run(|| {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        let bundle = app.bundleIdentifier().map(|id| id.to_string());
        Some(Front {
            pid: app.processIdentifier(),
            name: name(&app, bundle.as_deref()),
            bundle,
        })
    })
    .flatten()
}

pub fn frontmost_app() -> Option<AppRef> {
    let app = front().filter(|app| !app.is_talx())?;
    Some(AppRef {
        id: app.bundle.unwrap_or_else(|| app.name.clone()),
        name: app.name,
    })
}

/// Apps with a Dock icon. Background helpers would only be noise in a list to choose from.
pub fn running_apps() -> Vec<AppRef> {
    main_thread::run(|| {
        let mut apps: Vec<AppRef> = NSWorkspace::sharedWorkspace()
            .runningApplications()
            .iter()
            .filter(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular)
            .filter(|app| app.processIdentifier() as u32 != std::process::id())
            .map(|app| {
                let bundle = app.bundleIdentifier().map(|id| id.to_string());
                let name = name(&app, bundle.as_deref());
                AppRef {
                    id: bundle.unwrap_or_else(|| name.clone()),
                    name,
                }
            })
            .collect();
        apps.sort_by_cached_key(|app| (app.name.to_lowercase(), app.id.clone()));
        apps.dedup_by(|a, b| a.id == b.id);
        apps
    })
    .unwrap_or_default()
}

fn name(app: &Retained<NSRunningApplication>, bundle: Option<&str>) -> String {
    let name = app.localizedName().map(|name| name.to_string());
    name.or_else(|| bundle.map(str::to_owned))
        .unwrap_or_else(|| "Unknown app".into())
}
