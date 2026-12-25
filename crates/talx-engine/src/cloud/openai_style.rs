//! Groq, OpenAI, Mistral and OpenRouter: the same upload form, with different fields in it.

use super::split::Sound;
use super::{languages, words, CloudRequest, Heard};
use crate::providers::Account;
use crate::{http, Result};
use reqwest::multipart::{Form, Part};
use serde_json::Value;
use talx_core::ProviderId;

pub(super) async fn hear(
    account: &Account,
    model: &str,
    sound: &Sound,
    request: &CloudRequest<'_>,
) -> Result<Heard> {
    let fields = fields(account.provider, model, request);
    let answer = http::ask(account.name, http::patience(sound.seconds), || {
        let form = fields.iter().fold(
            Form::new().text("model", model.to_owned()),
            |form, (name, value)| form.text(*name, value.clone()),
        );
        Ok(account
            .post("/audio/transcriptions")?
            .multipart(form.part("file", flac_part(sound)?)))
    })
    .await?;
    let language = answer
        .get("language")
        .or_else(|| answer.pointer("/languages/0/code"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    match answer.get("text").and_then(Value::as_str) {
        Some(text) => Ok(Heard {
            text: text.to_owned(),
            language,
        }),
        None => Err(http::unreadable(account.name)),
    }
}

pub(super) fn flac_part(sound: &Sound) -> Result<Part> {
    let part = Part::bytes(sound.flac.clone()).file_name("speech.flac");
    part.mime_str("audio/flac")
        .map_err(|_| http::unreadable("This computer"))
}

fn fields(
    provider: ProviderId,
    model: &str,
    request: &CloudRequest<'_>,
) -> Vec<(&'static str, String)> {
    let mut fields = vec![];
    let codes = languages::codes(request.languages);
    match provider {
        ProviderId::Openai if model.starts_with("gpt-transcribe") => {
            fields.push(("response_format", "json".to_owned()));
            fields.extend(
                codes
                    .into_iter()
                    .filter(|code| code.len() == 2)
                    .map(|code| ("languages[]", code)),
            );
            fields.extend(
                words(request.vocabulary, 100, 1000)
                    .into_iter()
                    .map(|word| ("keywords[]", word.to_owned())),
            );
        }
        ProviderId::Mistral => {
            let mut codes = languages::mistral(request.languages);
            match codes.len() {
                // Asking for the language back is refused together with naming one.
                1 => fields.push(("language", codes.remove(0))),
                _ => {
                    fields.extend(codes.into_iter().map(|code| ("languages", code)));
                    fields.push(("return_language", "true".to_owned()));
                }
            }
            fields.extend(
                words(request.vocabulary, 100, 1000)
                    .into_iter()
                    .map(|word| ("context_bias", word.to_owned())),
            );
        }
        _ => {
            if provider == ProviderId::Groq {
                // The longer answer names the language.
                fields.push(("response_format", "verbose_json".to_owned()));
            }
            fields.extend(languages::only_one(request.languages).map(|code| ("language", code)));
            // Whisper reads this as the text before the recording and keeps to its spelling.
            let words = words(request.vocabulary, 100, 200);
            if !words.is_empty() {
                fields.push(("prompt", format!("{}.", words.join(", "))));
            }
        }
    }
    fields
}
