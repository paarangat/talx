//! New versions, from the releases page on GitHub.
//!
//! Updates are signed, and an app without the public key cannot check a signature. So updates are
//! off until the release owner has done this once:
//!   1. `pnpm tauri signer generate -w talx.key`, and keep a safe copy of the file: installed apps
//!      accept updates from no other key.
//!   2. Put the public key into `plugins.updater.pubkey` in `tauri.conf.json`.
//!   3. Give the release build the private key in `TAURI_SIGNING_PRIVATE_KEY` (and
//!      `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`), and set `bundle.createUpdaterArtifacts` to true.

use crate::app::Talx;
use std::sync::Arc;
use talx_core::{Problem, ProblemKind, UpdateInfo};
use tauri::{AppHandle, Config, Manager};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

/// False in builds without a public key. The updater plugin is left out of those.
pub fn has_key(config: &Config) -> bool {
    let key = config.plugins.0.get("updater").and_then(|u| u["pubkey"].as_str());
    key.is_some_and(|k| !k.is_empty())
}

pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, Problem> {
    let update = find(app).await?;
    Ok(update.map(|u| UpdateInfo { version: u.version, notes: u.body.unwrap_or_default() }))
}

/// Downloads, installs and starts the new version. Does not return when it works.
pub async fn install(app: &AppHandle) -> Result<(), Problem> {
    let Some(update) = find(app).await? else {
        return Ok(());
    };
    let bytes = update.download(|_, _| {}, || {}).await.map_err(|e| {
        log::warn!("update not downloaded: {e}");
        problem(
            ProblemKind::Offline,
            "The new version did not arrive completely. Check your internet connection and try again.",
        )
    })?;
    // Asked after the download, which can take minutes.
    let phase = app.state::<Arc<Talx>>().session.state().phase;
    if crate::records(phase) || crate::works(phase) {
        return Err(problem(
            ProblemKind::Unknown,
            "Talx is still listening. Finish talking first, then update.",
        ));
    }
    update.install(bytes).map_err(|e| {
        log::error!("update not installed: {e}");
        problem(
            ProblemKind::Unknown,
            "The new version could not be installed. Download it from the Talx releases page instead.",
        )
    })?;
    app.restart()
}

async fn find(app: &AppHandle) -> Result<Option<Update>, Problem> {
    if !has_key(app.config()) {
        return Err(problem(
            ProblemKind::Unknown,
            "This copy of Talx cannot update itself. New versions are on the Talx releases page.",
        ));
    }
    let answer = match app.updater() {
        Ok(updater) => updater.check().await,
        Err(e) => Err(e),
    };
    match answer {
        Ok(update) => Ok(update),
        // There is no release yet, or its list of files is still being made.
        Err(Error::ReleaseNotFound) => Ok(None),
        Err(e) => {
            log::warn!("no answer about updates: {e}");
            Err(problem(
                ProblemKind::Offline,
                "Talx could not look for a new version. Check your internet connection and try again.",
            ))
        }
    }
}

fn problem(kind: ProblemKind, message: &str) -> Problem {
    Problem { kind, message: message.into(), action: None }
}
