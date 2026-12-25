use super::split::Sound;
use super::{languages, words, CloudRequest, Heard};
use crate::providers::Account;
use crate::{http, Result};
use reqwest::{Method, Url};
use serde_json::Value;

pub(super) async fn hear(
    account: &Account,
    model: &str,
    sound: &Sound,
    request: &CloudRequest<'_>,
) -> Result<Heard> {
    let mut query = vec![
        ("model", model.to_owned()),
        ("smart_format", "true".to_owned()),
    ];
    query.extend(languages::deepgram(request.languages));
    // Deepgram advises 20 to 50 terms and refuses more than 500 tokens.
    query.extend(
        words(request.vocabulary, 50, 450)
            .into_iter()
            .map(|word| ("keyterm", word.to_owned())),
    );
    let url = Url::parse_with_params(&format!("{}/listen", account.base), &query)
        .map_err(|_| http::unreadable(account.name))?;

    let answer = http::ask(account.name, http::patience(sound.seconds), || {
        Ok(account
            .request(Method::POST, url.as_str())?
            .header("content-type", "audio/flac")
            .body(sound.flac.clone()))
    })
    .await?;
    let best = answer
        .pointer("/results/channels/0/alternatives/0")
        .ok_or_else(|| http::unreadable(account.name))?;
    Ok(Heard {
        text: best
            .get("transcript")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        language: best
            .pointer("/languages/0")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}
