//! One segment to words, wherever you chose to have it heard.

use super::cut::Segment;
use super::words::is_invented;
use crate::cloud::{self, CloudRequest};
use crate::{providers, Engine, Request, Result, Transcript, RATE};
use talx_core::Place;

/// With less speech than this (1.2 s), engines tend to make something up.
const ALMOST_NOTHING: usize = RATE as usize * 6 / 5;

pub(super) async fn hear(engine: &Engine, request: &Request, segment: &Segment) -> Result<Transcript> {
    let mut heard = match request.speech.place {
        Place::Device => on_device(engine, request, segment).await?,
        Place::Cloud => cloud::transcribe(engine, segment.samples.clone(), &cloud_request(request)).await?,
    };
    if segment.cut.speech < ALMOST_NOTHING && is_invented(&heard.text) {
        heard.text.clear();
    }
    Ok(heard)
}

async fn on_device(engine: &Engine, request: &Request, segment: &Segment) -> Result<Transcript> {
    let (local, model, chosen) = (engine.local(), &request.speech.local_model, &request.speech.languages);
    let only = if let [only] = &chosen[..] { Some(only.as_str()) } else { None };
    let heard = local.transcribe(model, segment.samples.clone(), only, &request.vocabulary).await?;
    // Mistaken for a language you do not speak, so the words are wrong too.
    let mistaken = chosen.len() > 1
        && heard.language.as_deref().is_some_and(|heard| !chosen.iter().any(|one| base(one) == base(heard)));
    if !mistaken {
        return Ok(heard);
    }
    Ok(local
        .transcribe(model, segment.samples.clone(), Some(&chosen[0]), &request.vocabulary)
        .await
        .unwrap_or(heard))
}

/// "pt-BR" is "pt".
fn base(language: &str) -> String {
    language.split(['-', '_']).next().unwrap_or_default().to_lowercase()
}

pub(super) fn cloud_request(request: &Request) -> CloudRequest<'_> {
    CloudRequest {
        provider: request.speech.cloud_provider,
        model: &request.speech.cloud_model,
        languages: &request.speech.languages,
        vocabulary: &request.vocabulary,
    }
}

pub(super) fn engine_name(engine: &Engine, request: &Request) -> String {
    match request.speech.place {
        Place::Device => engine.local().name(&request.speech.local_model),
        Place::Cloud => providers::facts(request.speech.cloud_provider).engine.into(),
    }
}
