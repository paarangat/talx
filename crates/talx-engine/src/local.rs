//! Speech models that run on this computer.

use crate::{EngineConfig, Result, Transcript};
use std::sync::Arc;
use talx_core::LocalModel;

pub const WORKER_FLAG: &str = "--engine-worker";

pub struct Local {
    _p: (),
}

impl Local {
    pub(crate) fn new(_config: &EngineConfig, _on_model: Arc<dyn Fn(LocalModel) + Send + Sync>) -> Self {
        todo!()
    }
    pub fn models(&self) -> Vec<LocalModel> {
        todo!()
    }
    /// Resumable, checked against a pinned hash, moved into place only when it matches.
    pub async fn download(&self, _id: &str) -> Result<()> {
        todo!()
    }
    pub fn cancel_download(&self, _id: &str) {
        todo!()
    }
    pub fn delete(&self, _id: &str) -> Result<()> {
        todo!()
    }
    pub(crate) fn warm(&self, _id: &str) {
        todo!()
    }
    /// Frees the model's memory after this many idle minutes. 0 frees it at once.
    pub fn set_keep_ready(&self, _minutes: u32) {
        todo!()
    }
    #[allow(dead_code)]
    pub(crate) async fn transcribe(&self, _model: &str, _samples: Arc<Vec<f32>>, _language: Option<&str>, _vocabulary: &[String]) -> Result<Transcript> {
        todo!()
    }
}

/// The engine process. Reads requests on stdin, answers on stdout.
pub(crate) fn worker_main() {
    todo!()
}
