//! API keys. macOS Keychain, Windows Credential Manager, or the desktop's secret store on
//! Linux; without one, a file only you can read.

use crate::Result;
use std::path::Path;
use talx_core::ProviderId;

pub struct Keys {
    _p: (),
}

impl Keys {
    pub(crate) fn new(_data_dir: &Path) -> Self {
        todo!()
    }
    pub fn get(&self, _provider: ProviderId) -> Option<String> {
        todo!()
    }
    /// Cached: does not open the keychain each time.
    pub fn has(&self, _provider: ProviderId) -> bool {
        todo!()
    }
    pub fn set(&self, _provider: ProviderId, _key: &str) -> Result<()> {
        todo!()
    }
    pub fn delete(&self, _provider: ProviderId) -> Result<()> {
        todo!()
    }
}
