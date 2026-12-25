//! Turns a live recording into words while it is still running.

use crate::{Engine, Request, Result, Transcript};
use std::sync::Arc;
use talx_core::LiveWords;

#[derive(Clone, Debug)]
pub enum Heard {
    Words(LiveWords),
    /// Keep-listening mode: a finished piece, ready to be written.
    Piece(Transcript),
    /// How long nobody has spoken, about four times a second. For stopping after silence.
    Quiet { ms: u32 },
}

pub struct Listener {
    _p: (),
}

impl Listener {
    pub(crate) fn start(_engine: Engine, _request: Request, _on: Arc<dyn Fn(Heard) + Send + Sync>) -> Self {
        todo!()
    }
    /// Never blocks.
    pub fn push(&self, _samples: Arc<Vec<f32>>) {
        todo!()
    }
    /// Everything said, once the last sample is through. In keep-listening mode the pieces
    /// already sent are not repeated.
    pub async fn finish(self) -> Result<Transcript> {
        todo!()
    }
    pub fn cancel(self) {
        todo!()
    }
}

pub(crate) async fn transcribe(_engine: &Engine, _samples: Arc<Vec<f32>>, _request: &Request, _progress: &(dyn Fn(f32) + Send + Sync)) -> Result<Transcript> {
    todo!()
}
