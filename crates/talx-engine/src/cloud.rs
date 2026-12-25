//! Speech providers on the internet. Only used when you choose one and add your own key.

use crate::{Engine, Result, Transcript};
use std::sync::Arc;
use talx_core::ProviderId;

pub struct CloudRequest<'a> {
    pub provider: ProviderId,
    /// Empty means the provider's default.
    pub model: &'a str,
    pub languages: &'a [String],
    pub vocabulary: &'a [String],
}

pub(crate) async fn transcribe(_engine: &Engine, _samples: Arc<Vec<f32>>, _request: &CloudRequest<'_>) -> Result<Transcript> {
    todo!()
}

/// A provider that hears while you speak (Soniox).
#[async_trait::async_trait]
pub(crate) trait LiveCloud: Send {
    /// 16 kHz mono. Buffers until the connection is up.
    async fn push(&mut self, samples: &[f32]) -> Result<()>;
    async fn finish(self: Box<Self>) -> Result<Transcript>;
}

/// `None` when the provider only takes whole recordings.
pub(crate) fn live(_engine: &Engine, _request: &CloudRequest<'_>, _on_words: Arc<dyn Fn(talx_core::LiveWords) + Send + Sync>) -> Option<Result<Box<dyn LiveCloud>>> {
    todo!()
}
