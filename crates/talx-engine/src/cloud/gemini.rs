use super::split::Sound;
use super::{languages, words, CloudRequest, Heard};
use crate::providers::Account;
use crate::{http, Result};
use base64::prelude::{Engine as _, BASE64_STANDARD};
use serde_json::{json, Value};

pub(super) async fn hear(
    account: &Account,
    model: &str,
    sound: &Sound,
    request: &CloudRequest<'_>,
) -> Result<Heard> {
    let body = json!({
        "model": model,
        "input": [{ "type": "audio", "data": BASE64_STANDARD.encode(&sound.flac), "mime_type": "audio/flac" }],
        // Google keeps recordings for up to 55 days unless told not to.
        "store": false,
        "generation_config": { "transcription_config": {
            "language_codes": languages::gemini(request.languages),
            "custom_vocabulary": words(request.vocabulary, 500, 5000),
            "mode": { "type": "verbatim" },
        } },
    });
    let answer = http::ask(account.name, http::patience(sound.seconds), || {
        Ok(account.post("/interactions")?.json(&body))
    })
    .await?;

    let steps = answer
        .get("steps")
        .and_then(Value::as_array)
        .ok_or_else(|| http::unreadable(account.name))?;
    let written = steps
        .iter()
        .filter(|step| step["type"] == "model_output")
        .filter_map(|step| step["content"].as_array())
        .flatten();
    let mut heard = Heard {
        text: String::new(),
        language: None,
    };
    for piece in written.filter(|piece| piece["type"] == "text") {
        heard
            .text
            .push_str(piece["text"].as_str().unwrap_or_default());
        if heard.language.is_none() {
            let words = piece["annotations"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            heard.language = words
                .iter()
                .find_map(|word| word["language_code"].as_str())
                .map(str::to_owned);
        }
    }
    Ok(heard)
}
