//! The writing model: any OpenAI-compatible server, on this computer or in the cloud.

use crate::{Engine, Result};
use talx_core::{prompt::Prompt, WritingSettings};

pub(crate) async fn write(_engine: &Engine, _writing: &WritingSettings, _prompt: &Prompt) -> Result<String> {
    todo!()
}
