use super::openai_style::flac_part;
use super::split::Sound;
use super::{languages, words, CloudRequest, Heard};
use crate::providers::Account;
use crate::{http, Result};
use reqwest::multipart::{Form, Part};
use serde_json::{Map, Value};

pub(super) async fn hear(
    account: &Account,
    model: &str,
    sound: &Sound,
    request: &CloudRequest<'_>,
) -> Result<Heard> {
    let mut config = Map::new();
    let codes = languages::assemblyai(request.languages);
    if !codes.is_empty() {
        config.insert("language_codes".into(), codes.into());
    }
    let terms = words(request.vocabulary, 100, 4000);
    if !terms.is_empty() {
        config.insert("keyterms_prompt".into(), terms.into());
    }
    let config = Value::Object(config).to_string();

    let answer = http::ask(account.name, http::patience(sound.seconds), || {
        let config = Part::text(config.clone())
            .mime_str("application/json")
            .map_err(|_| http::unreadable(account.name))?;
        // The settings have to come before the sound.
        let form = Form::new()
            .part("config", config)
            .part("audio", flac_part(sound)?);
        Ok(account
            .post("/transcribe")?
            .header("X-AAI-Model", model)
            .multipart(form))
    })
    .await?;
    let text = answer
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| http::unreadable(account.name))?;
    Ok(Heard {
        text: text.to_owned(),
        language: None,
    })
}
