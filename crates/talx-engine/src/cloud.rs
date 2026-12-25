//! Speech providers on the internet. Only used when you choose one and add your own key.

mod assemblyai;
mod deepgram;
mod elevenlabs;
mod flac;
mod gemini;
mod languages;
mod openai_style;
mod soniox;
mod soniox_live;
mod split;

use crate::providers::{facts, Account};
use crate::{http, problem, Engine, Result, Transcript, RATE};
use split::Sound;
use std::sync::Arc;
use talx_core::{ProblemKind, ProviderId};

pub struct CloudRequest<'a> {
    pub provider: ProviderId,
    /// Empty means the provider's default.
    pub model: &'a str,
    pub languages: &'a [String],
    pub vocabulary: &'a [String],
}

/// What a provider heard in one piece of a recording.
struct Heard {
    text: String,
    /// In whatever way the provider writes it.
    language: Option<String>,
}

pub(crate) async fn transcribe(
    engine: &Engine,
    samples: Arc<Vec<f32>>,
    request: &CloudRequest<'_>,
) -> Result<Transcript> {
    if facts(request.provider).speech_model.is_empty() {
        let name = facts(request.provider).name;
        return Err(problem(
            ProblemKind::ModelMissing,
            format!("{name} can write but not listen. Choose another voice engine."),
        ));
    }
    listen(
        &Account::open(engine.keys(), request.provider).await?,
        samples,
        request,
    )
    .await
}

async fn listen(
    account: &Account,
    mut samples: Arc<Vec<f32>>,
    request: &CloudRequest<'_>,
) -> Result<Transcript> {
    let engine = facts(account.provider).engine.to_owned();
    if samples.is_empty() {
        return Ok(Transcript {
            engine,
            ..Transcript::default()
        });
    }
    // Some providers refuse recordings under a tenth of a second.
    let shortest = RATE as usize / 2;
    if samples.len() < shortest {
        Arc::make_mut(&mut samples).resize(shortest, 0.0);
    }
    let (max_bytes, max_seconds) = limits(account.provider);
    let sounds = tokio::task::spawn_blocking(move || split::fit(&samples, max_bytes, max_seconds))
        .await
        .map_err(|_| {
            problem(
                ProblemKind::Unknown,
                "Talx could not prepare this recording. Try again.",
            )
        })?;

    let mut pieces = vec![];
    let mut language = None;
    for sound in &sounds {
        let heard = hear(account, sound, request).await?;
        if !heard.text.trim().is_empty() {
            language = language.or(heard.language);
        }
        pieces.push(heard.text);
    }
    let text = split::join(pieces);
    let language = language
        .and_then(|said| languages::heard(&said))
        .or_else(|| languages::only_one(request.languages));
    Ok(Transcript {
        language: language.filter(|_| !text.is_empty()),
        text,
        engine,
    })
}

/// The largest upload and the longest recording each provider takes, with room for the rest of
/// the request.
fn limits(provider: ProviderId) -> (usize, f32) {
    const MB: usize = 1_000_000;
    const HOUR: f32 = 3600.0;
    match provider {
        ProviderId::Assemblyai => (250 * MB, HOUR / 3.0 - 5.0),
        // 20 MB for the whole request, where sound grows by a third.
        ProviderId::Gemini => (14 * MB, HOUR),
        ProviderId::Deepgram | ProviderId::Elevenlabs | ProviderId::Mistral => {
            (1000 * MB, 2.0 * HOUR)
        }
        ProviderId::Soniox => (1000 * MB, 5.0 * HOUR - 5.0),
        _ => (24 * MB, 2.0 * HOUR),
    }
}

async fn hear(account: &Account, sound: &Sound, request: &CloudRequest<'_>) -> Result<Heard> {
    let default = facts(account.provider).speech_model;
    let model = if request.model.is_empty() {
        default
    } else {
        request.model
    };
    match account.provider {
        ProviderId::Deepgram => deepgram::hear(account, model, sound, request).await,
        ProviderId::Elevenlabs => elevenlabs::hear(account, model, sound, request).await,
        ProviderId::Assemblyai => assemblyai::hear(account, model, sound, request).await,
        ProviderId::Gemini => gemini::hear(account, model, sound, request).await,
        ProviderId::Soniox => soniox::hear(account, sound, request).await,
        _ => openai_style::hear(account, model, sound, request).await,
    }
}

/// The first dictionary words that fit a provider's limits. `max_tokens` is counted roughly and
/// on the safe side.
fn words(vocabulary: &[String], max_words: usize, max_tokens: usize) -> Vec<&str> {
    let mut left = max_tokens;
    vocabulary
        .iter()
        .map(|word| word.trim())
        // Longer entries are text to paste, not something to listen for.
        .filter(|word| {
            !word.is_empty()
                && word.chars().count() <= 50
                && word.split_whitespace().count() <= 5
                && !word.contains(['<', '>', '\n', '\r'])
        })
        .take(max_words)
        .take_while(|word| {
            let tokens = 1 + word
                .chars()
                .map(|c| if c.is_ascii() { 1 } else { 4 })
                .sum::<usize>()
                .div_ceil(2);
            let fits = tokens <= left;
            left = left.saturating_sub(tokens);
            fits
        })
        .collect()
}

/// A provider that hears while you speak (Soniox).
#[async_trait::async_trait]
pub(crate) trait LiveCloud: Send {
    /// 16 kHz mono. Buffers until the connection is up.
    async fn push(&mut self, samples: &[f32]) -> Result<()>;
    async fn finish(self: Box<Self>) -> Result<Transcript>;
}

/// `None` when the provider only takes whole recordings. For those, the connection is opened now,
/// so that the recording can leave without delay when you stop speaking. Must be called inside a
/// tokio runtime.
pub(crate) fn live(
    engine: &Engine,
    request: &CloudRequest<'_>,
    on_words: Arc<dyn Fn(talx_core::LiveWords) + Send + Sync>,
) -> Option<Result<Box<dyn LiveCloud>>> {
    let (keys, provider) = (engine.keys().clone(), request.provider);
    if provider == ProviderId::Soniox {
        let account = async move { Account::open(&keys, provider).await };
        return Some(Ok(Box::new(soniox_live::Live::start(
            account, request, on_words,
        ))));
    }
    tokio::spawn(async move {
        // Reading the key now also gets the keychain's question out of the way.
        if let Ok(account) = Account::open(&keys, provider).await {
            if let Ok(client) = http::client(&account.base) {
                let _ = client
                    .head(&account.base)
                    .timeout(std::time::Duration::from_secs(5))
                    .send()
                    .await;
            }
        }
    });
    None
}

#[cfg(test)]
mod tests;
