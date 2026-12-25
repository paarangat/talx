use super::{aside, Answer, App};
use talx_core::*;
use talx_engine::problem;
use tauri::command;

#[command]
pub async fn list_models(talx: App<'_>) -> Answer<Vec<LocalModel>> {
    let engine = talx.engine.clone();
    aside(move || engine.local().models()).await
}

#[command]
pub async fn download_model(talx: App<'_>, id: String) -> Answer<()> {
    let talx = talx.inner().clone();
    tokio::spawn(async move {
        match talx.engine.local().download(&id).await {
            Ok(()) => {
                let speech = &talx.settings().speech;
                if speech.local_model == id {
                    talx.engine.rehearse(speech);
                }
            }
            Err(problem) => {
                log::warn!("download of {id} ended: {:?}", problem.kind);
                talx.session.say(problem);
            }
        }
    });
    Ok(())
}

#[command(async)]
pub fn cancel_download(talx: App<'_>, id: String) {
    talx.engine.local().cancel_download(&id);
}

#[command]
pub async fn delete_model(talx: App<'_>, id: String) -> Answer<()> {
    let engine = talx.engine.clone();
    aside(move || engine.local().delete(&id)).await?
}

#[command]
pub async fn list_providers(talx: App<'_>) -> Answer<Vec<Provider>> {
    Ok(talx.engine.providers(&talx.settings().writing).await)
}

#[command]
pub async fn save_key(talx: App<'_>, provider: ProviderId, key: String) -> Answer<KeyCheck> {
    let key = key.trim().to_string();
    if key.is_empty() {
        let missing = problem(ProblemKind::KeyMissing, "Paste your key first.");
        return Ok(KeyCheck { ok: false, problem: Some(missing), models: vec![] });
    }
    let settings = talx.settings();
    let own = settings.writing.provider == Some(provider);
    let base_url = if own { settings.writing.base_url.as_str() } else { "" };
    let check = talx.engine.check(provider, Some(&key), base_url).await;
    if check.ok {
        let engine = talx.engine.clone();
        // The keychain may ask for a password, and people take their time to type it.
        aside(move || engine.keys().set(provider, &key)).await??;
        talx.changed(Changed::Providers);
    }
    Ok(check)
}

#[command]
pub async fn delete_key(talx: App<'_>, provider: ProviderId) -> Answer<()> {
    let engine = talx.engine.clone();
    aside(move || engine.keys().delete(provider)).await??;
    talx.changed(Changed::Providers);
    Ok(())
}

#[command]
pub async fn check_provider(talx: App<'_>, provider: ProviderId, base_url: String) -> Answer<KeyCheck> {
    let engine = talx.engine.clone();
    let key = aside(move || engine.keys().get(provider)).await?;
    Ok(talx.engine.check(provider, key.as_deref(), &base_url).await)
}
