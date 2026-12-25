//! Who can listen and who can write, and whether they are ready.

use crate::Engine;
use talx_core::{KeyCheck, Provider, ProviderId, WritingSettings};

pub(crate) async fn list(_engine: &Engine, _writing: &WritingSettings) -> Vec<Provider> {
    todo!()
}

pub(crate) async fn check(_engine: &Engine, _provider: ProviderId, _key: Option<&str>, _base_url: &str) -> KeyCheck {
    todo!()
}
