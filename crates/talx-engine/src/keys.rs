//! API keys. macOS Keychain, Windows Credential Manager, or the desktop's secret store on
//! Linux; without one, a file only you can read.
//!
//! Which providers have a key is remembered in a small file without the keys, so that the
//! keychain is not opened (and macOS does not ask for permission) until a key is needed.

use crate::{problem, Result};
use parking_lot::Mutex;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use talx_core::{ProblemKind, ProviderId};

const SERVICE: &str = "com.talx.app";

/// Cheap to clone.
#[derive(Clone)]
pub struct Keys {
    shared: Arc<Shared>,
}

struct Shared {
    /// Names only.
    list_file: PathBuf,
    /// Linux without a secret store.
    secret_file: PathBuf,
    /// Tests must not touch the keychain of whoever runs them.
    keychain: bool,
    state: Mutex<State>,
    /// The system stores do not like to be asked for the same entry twice at once.
    store: Mutex<()>,
}

struct State {
    present: BTreeSet<String>,
    /// Keys read since the start.
    known: HashMap<ProviderId, String>,
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Keys({} saved)", self.shared.state.lock().present.len())
    }
}

impl Keys {
    pub(crate) fn new(data_dir: &Path) -> Self {
        let list_file = data_dir.join("keys.json");
        let present = std::fs::read(&list_file)
            .ok()
            .and_then(|list| serde_json::from_slice(&list).ok())
            .unwrap_or_default();
        Self {
            shared: Arc::new(Shared {
                list_file,
                secret_file: data_dir.join("keys-private.json"),
                keychain: !cfg!(test),
                state: Mutex::new(State {
                    present,
                    known: HashMap::new(),
                }),
                store: Mutex::new(()),
            }),
        }
    }

    /// Opens the keychain the first time, which can make macOS ask for permission. Blocks until
    /// that is answered.
    pub fn get(&self, provider: ProviderId) -> Option<String> {
        if let Some(key) = self.shared.state.lock().known.get(&provider) {
            return Some(key.clone());
        }
        if !self.has(provider) {
            return None;
        }
        let key = self.shared.read(&account(provider))?;
        self.shared.state.lock().known.insert(provider, key.clone());
        Some(key)
    }

    /// Cached: does not open the keychain.
    pub fn has(&self, provider: ProviderId) -> bool {
        self.shared
            .state
            .lock()
            .present
            .contains(&account(provider))
    }

    pub fn set(&self, provider: ProviderId, key: &str) -> Result<()> {
        let key = key.trim();
        if key.is_empty() {
            return Err(problem(ProblemKind::KeyMissing, "Paste a key first."));
        }
        self.shared.write(&account(provider), key)?;
        let mut state = self.shared.state.lock();
        state.known.insert(provider, key.to_owned());
        state.present.insert(account(provider));
        self.shared.remember(&state.present)
    }

    pub fn delete(&self, provider: ProviderId) -> Result<()> {
        if !self.has(provider) {
            return Ok(());
        }
        self.shared.remove(&account(provider))?;
        let mut state = self.shared.state.lock();
        state.known.remove(&provider);
        state.present.remove(&account(provider));
        self.shared.remember(&state.present)
    }

    /// The key, or a sentence about why there is none. Does not hold up other tasks.
    pub(crate) async fn require(&self, provider: ProviderId, name: &str) -> Result<String> {
        if !self.has(provider) {
            return Err(problem(
                ProblemKind::KeyMissing,
                format!("Add your {name} key first."),
            ));
        }
        let keys = self.clone();
        let key = tokio::task::spawn_blocking(move || keys.get(provider))
            .await
            .ok()
            .flatten();
        key.ok_or_else(|| problem(ProblemKind::KeyMissing, format!("This computer did not hand out your {name} key. Allow Talx to use it, or add the key again.")))
    }
}

/// The provider's name in settings files, "groq" or "lmStudio".
fn account(provider: ProviderId) -> String {
    serde_json::to_value(provider)
        .ok()
        .and_then(|id| id.as_str().map(str::to_owned))
        .unwrap_or_default()
}

impl Shared {
    fn read(&self, account: &str) -> Option<String> {
        let _one_at_a_time = self.store.lock();
        if let Some(key) = self.file().remove(account) {
            return Some(key);
        }
        self.system(account, |entry| entry.get_password())
            .and_then(|read| read.ok())
    }

    fn write(&self, account: &str, key: &str) -> Result<()> {
        let _one_at_a_time = self.store.lock();
        let mut file = self.file();
        if let Some(Ok(())) = self.system(account, |entry| entry.set_password(key)) {
            // An older copy in the file would win over the new key.
            return if file.remove(account).is_some() {
                self.save_file(&file)
            } else {
                Ok(())
            };
        }
        if self.keychain && !cfg!(target_os = "linux") {
            return Err(problem(ProblemKind::Unknown, "This computer did not let Talx save the key. Allow it to use the keychain and try again."));
        }
        file.insert(account.to_owned(), key.to_owned());
        self.save_file(&file)
    }

    fn remove(&self, account: &str) -> Result<()> {
        let _one_at_a_time = self.store.lock();
        let mut file = self.file();
        if file.remove(account).is_some() {
            self.save_file(&file)?;
        }
        match self.system(account, |entry| entry.delete_credential()) {
            None | Some(Ok(()) | Err(keyring::Error::NoEntry)) => Ok(()),
            // Without a store there is nothing left to delete on Linux.
            Some(Err(_)) if cfg!(target_os = "linux") => Ok(()),
            Some(Err(_)) => Err(problem(ProblemKind::Unknown, "This computer did not let Talx delete the key. Allow it to use the keychain and try again.")),
        }
    }

    /// Runs on its own thread: on Linux the store waits for an answer with a runtime of its own,
    /// which fails on a thread that already runs one.
    fn system<T: Send>(
        &self,
        account: &str,
        act: impl FnOnce(&keyring::Entry) -> keyring::Result<T> + Send,
    ) -> Option<keyring::Result<T>> {
        if !self.keychain {
            return None;
        }
        let result = std::thread::scope(|scope| {
            scope
                .spawn(|| keyring::Entry::new(SERVICE, account).and_then(|entry| act(&entry)))
                .join()
        })
        .ok()?;
        if let Err(error) = &result {
            // `Debug` of this error can contain the key; `Display` cannot.
            log::warn!("key store, {account}: {error}");
        }
        Some(result)
    }

    fn file(&self) -> BTreeMap<String, String> {
        std::fs::read(&self.secret_file)
            .ok()
            .and_then(|file| serde_json::from_slice(&file).ok())
            .unwrap_or_default()
    }

    fn save_file(&self, keys: &BTreeMap<String, String>) -> Result<()> {
        if keys.is_empty() {
            let _ = std::fs::remove_file(&self.secret_file);
            return Ok(());
        }
        save(&self.secret_file, keys)
    }

    fn remember(&self, present: &BTreeSet<String>) -> Result<()> {
        save(&self.list_file, present)
    }
}

/// Writes next to the old file and swaps, so a crash never leaves half a file. Only the user can
/// read it, from the first byte on.
fn save(path: &Path, content: &impl serde::Serialize) -> Result<()> {
    let write = || -> std::io::Result<()> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let fresh = path.with_extension("new");
        let _ = std::fs::remove_file(&fresh);
        let mut file = options.open(&fresh)?;
        file.write_all(&serde_json::to_vec(content)?)?;
        file.sync_all()?;
        std::fs::rename(&fresh, path)
    };
    write().map_err(|error| {
        log::error!("could not save the list of keys: {error}");
        problem(
            ProblemKind::StorageFull,
            "Talx could not save the key. Check that there is free space on this computer.",
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_survives_a_restart_and_only_its_owner_can_read_it() {
        let dir = tempfile::tempdir().unwrap();
        Keys::new(dir.path())
            .set(ProviderId::LmStudio, "  not-a-real-key\n")
            .unwrap();

        let keys = Keys::new(dir.path());
        assert!(keys.has(ProviderId::LmStudio));
        assert!(!keys.has(ProviderId::Groq));
        assert_eq!(
            keys.get(ProviderId::LmStudio).as_deref(),
            Some("not-a-real-key")
        );
        assert_eq!(
            std::fs::read_to_string(dir.path().join("keys.json")).unwrap(),
            r#"["lmStudio"]"#
        );
        assert!(!format!("{keys:?}").contains("not-a-real-key"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.path().join("keys-private.json"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        keys.delete(ProviderId::LmStudio).unwrap();
        assert_eq!(keys.get(ProviderId::LmStudio), None);
        assert!(!Keys::new(dir.path()).has(ProviderId::LmStudio));
        assert!(!dir.path().join("keys-private.json").exists());
    }

    #[tokio::test]
    async fn a_missing_key_is_explained() {
        let dir = tempfile::tempdir().unwrap();
        let problem = Keys::new(dir.path())
            .require(ProviderId::Groq, "Groq")
            .await
            .unwrap_err();
        assert_eq!(
            (problem.kind, problem.message.as_str()),
            (ProblemKind::KeyMissing, "Add your Groq key first.")
        );
    }
}
