//! Finished recordings: upload, wait, read, and delete both the recording and the text again.
//! Soniox would keep them for 30 days.

use super::openai_style::flac_part;
use super::split::Sound;
use super::{languages, words, CloudRequest, Heard};
use crate::providers::Account;
use crate::{http, Result};
use reqwest::multipart::Form;
use reqwest::Method;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::time::Duration;

const MODEL: &str = "stt-async-v6";
const QUICK: Duration = Duration::from_secs(15);

pub(super) async fn hear(
    account: &Account,
    sound: &Sound,
    request: &CloudRequest<'_>,
) -> Result<Heard> {
    let limit = http::patience(sound.seconds);
    tokio::time::timeout(limit, upload_and_wait(account, sound, request, limit))
        .await
        .unwrap_or_else(|_| Err(http::too_slow(account.name)))
}

async fn upload_and_wait(
    account: &Account,
    sound: &Sound,
    request: &CloudRequest<'_>,
    limit: Duration,
) -> Result<Heard> {
    let name = account.name;
    let mut leftovers = Leftovers {
        account: account.clone(),
        paths: vec![],
    };

    let file = http::ask(name, limit, || {
        Ok(account
            .post("/files")?
            .multipart(Form::new().part("file", flac_part(sound)?)))
    })
    .await?;
    let file = id(&file, name)?;
    leftovers.paths.push(format!("/files/{file}"));

    let mut job = hints(request);
    job.insert("model".into(), MODEL.into());
    job.insert("file_id".into(), file.into());
    let job = http::ask(name, QUICK, || {
        Ok(account.post("/transcriptions")?.json(&job))
    })
    .await?;
    let job = format!("/transcriptions/{}", id(&job, name)?);
    leftovers.paths.insert(0, job.clone());

    let mut pause = Duration::from_millis(200);
    loop {
        let state = http::ask(name, QUICK, || account.get(&job)).await?;
        match state["status"].as_str() {
            Some("completed") => break,
            Some("error") => {
                log::warn!("{name} could not finish a recording");
                return Err(http::explain(
                    name,
                    400,
                    state["error_type"].as_str().unwrap_or_default(),
                ));
            }
            _ => tokio::time::sleep(pause).await,
        }
        pause = (pause * 3 / 2).min(Duration::from_secs(2));
    }
    let transcript = http::ask(name, QUICK, || account.get(&format!("{job}/transcript"))).await?;
    let tokens = transcript["tokens"]
        .as_array()
        .ok_or_else(|| http::unreadable(name))?;
    let mut spoken = Spoken::default();
    let text = tokens.iter().map(|token| spoken.add(token)).collect();
    Ok(Heard {
        text,
        language: spoken.most(),
    })
}

/// The settings both ways of listening share.
pub(super) fn hints(request: &CloudRequest<'_>) -> Map<String, Value> {
    let mut hints = Map::from_iter([("enable_language_identification".to_owned(), json!(true))]);
    let codes = languages::soniox(request.languages);
    if !codes.is_empty() {
        hints.insert("language_hints".into(), codes.into());
    }
    let terms = words(request.vocabulary, 500, 5000);
    if !terms.is_empty() {
        hints.insert("context".into(), json!({ "terms": terms }));
    }
    hints
}

fn id<'a>(answer: &'a Value, name: &str) -> Result<&'a str> {
    // It becomes part of an address, so nothing but the letters of an id gets through.
    let id = answer["id"].as_str().filter(|id| {
        !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    });
    id.ok_or_else(|| http::unreadable(name))
}

/// Which language most of the words were in.
#[derive(Default)]
pub(super) struct Spoken(HashMap<String, usize>);

impl Spoken {
    /// Counts a token and returns its text. Tokens bring their own spaces.
    pub fn add<'a>(&mut self, token: &'a Value) -> &'a str {
        let text = token["text"].as_str().unwrap_or_default();
        if let Some(language) = token["language"].as_str() {
            *self.0.entry(language.to_owned()).or_default() += text.chars().count();
        }
        text
    }
    pub fn most(self) -> Option<String> {
        self.0
            .into_iter()
            .max_by_key(|(_, count)| *count)
            .map(|(language, _)| language)
    }
}

/// Deletes what was uploaded, also after a problem or when you cancelled.
struct Leftovers {
    account: Account,
    paths: Vec<String>,
}

impl Drop for Leftovers {
    fn drop(&mut self) {
        let (account, paths) = (self.account.clone(), std::mem::take(&mut self.paths));
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        runtime.spawn(async move {
            for path in paths {
                let url = format!("{}{path}", account.base);
                let sent = async {
                    account
                        .request(Method::DELETE, &url)
                        .ok()?
                        .timeout(QUICK)
                        .send()
                        .await
                        .ok()
                };
                if !sent
                    .await
                    .is_some_and(|response| response.status().is_success())
                {
                    log::warn!("Soniox did not confirm that a recording was deleted");
                }
            }
        });
    }
}
