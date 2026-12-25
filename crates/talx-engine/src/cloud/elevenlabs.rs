use super::openai_style::flac_part;
use super::split::Sound;
use super::{languages, words, CloudRequest, Heard};
use crate::providers::Account;
use crate::{http, Result};
use reqwest::multipart::Form;
use serde_json::Value;

pub(super) async fn hear(
    account: &Account,
    model: &str,
    sound: &Sound,
    request: &CloudRequest<'_>,
) -> Result<Heard> {
    let mut fields = vec![
        ("model_id", model.to_owned()),
        ("tag_audio_events", "false".to_owned()),
        ("no_verbatim", "true".to_owned()),
    ];
    let mut codes = languages::codes(request.languages).into_iter();
    fields.extend(codes.next().map(|first| ("language_code", first)));
    if model == "scribe_v3" {
        fields.extend(codes.map(|other| ("secondary_language_codes", other)));
    }
    // More than 100 terms makes every recording cost at least 20 seconds.
    fields.extend(
        words(request.vocabulary, 100, 2000)
            .into_iter()
            .map(|word| ("keyterms", word.to_owned())),
    );

    let answer = http::ask(account.name, http::patience(sound.seconds), || {
        let form = fields.iter().fold(Form::new(), |form, (name, value)| {
            form.text(*name, value.clone())
        });
        Ok(account
            .post("/speech-to-text")?
            .multipart(form.part("file", flac_part(sound)?)))
    })
    .await?;
    let text = answer
        .get("text")
        .and_then(Value::as_str)
        .ok_or_else(|| http::unreadable(account.name))?;
    Ok(Heard {
        text: text.to_owned(),
        language: answer
            .get("language_code")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}
