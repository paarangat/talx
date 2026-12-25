use super::{aside, wrong, Answer, App};
use crate::app::{other_shortcuts, PLATFORM};
use crate::hotkeys;
use talx_core::{shortcuts, AppRef, Settings, ShortcutCheck};
use tauri::{command, AppHandle};

#[command]
pub fn get_settings(talx: App<'_>) -> Settings {
    (*talx.settings()).clone()
}

#[command]
pub async fn save_settings(talx: App<'_>, settings: Settings) -> Answer<Settings> {
    let talx = talx.inner().clone();
    aside(move || talx.save_settings(settings)).await?
}

#[command]
pub async fn check_shortcut(
    app: AppHandle,
    talx: App<'_>,
    action: String,
    keys: String,
) -> Answer<ShortcutCheck> {
    let settings = talx.settings();
    let others = other_shortcuts(&settings.shortcuts, &action)
        .ok_or_else(|| wrong("Talx does not know this shortcut."))?;
    if keys.is_empty() {
        return Ok(ShortcutCheck { ok: true, reason: None });
    }
    let check = shortcuts::check(&keys, PLATFORM, &others);
    if check.ok && !aside(move || hotkeys::can_register(&app, &keys)).await? {
        return Ok(ShortcutCheck {
            ok: false,
            reason: Some("Another app already uses this shortcut.".into()),
        });
    }
    Ok(check)
}

#[command]
pub async fn pause_shortcuts(app: AppHandle, paused: bool) -> Answer<()> {
    aside(move || hotkeys::pause(&app, paused)).await
}

#[command]
pub async fn list_running_apps() -> Answer<Vec<AppRef>> {
    aside(talx_platform::running_apps).await
}
