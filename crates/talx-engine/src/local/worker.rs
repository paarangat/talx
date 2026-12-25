//! The engine process: loads a speech model and hears one piece of sound after another.
//!
//! It is a process of its own so that a crash in a model never takes the app down, and so that
//! ending it gives all of its memory back.
// The handling of stdin and stdout is adapted from Handy (https://github.com/cjpais/Handy), MIT,
// Copyright (c) 2025 CJ Pais.

use super::protocol::{read_ask, write_answer, Answer, Ask, Fault, Hear, Words, HELLO};
use std::fs::File;
use std::io::{self, BufReader, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Instant;
use transcribe_cpp::{Backend, ErrorKind, Feature, Model, ModelOptions, RunOptions, Session, SessionOptions};

/// More threads than this only make the computer hot.
const MOST_THREADS: usize = 8;

pub(super) trait Ears {
    fn load(&mut self, model: &Path, careful: bool) -> Result<(), Fault>;
    fn hear(&mut self, samples: &[f32], how: &Hear) -> Result<(String, Option<String>), Fault>;
}

pub(crate) fn main() {
    // Without a console nobody reads this, and a crash report could contain what was said.
    std::panic::set_hook(Box::new(|_| {}));
    transcribe_cpp::disable_logging();
    // Nothing useful can be done about an error: the app notices that the process is gone.
    let _ = serve(&mut Engine::default());
}

/// Answers questions until the app closes the connection or is gone itself.
pub(super) fn serve(ears: &mut impl Ears) -> io::Result<()> {
    let mut answers = claim_stdout()?;
    answers.write_all(HELLO)?;
    answers.flush()?;

    let (asks, questions) = channel();
    std::thread::Builder::new().name("questions".into()).spawn(move || {
        let mut stdin = BufReader::new(io::stdin());
        while let Ok(ask) = read_ask(&mut stdin) {
            if asks.send(ask).is_err() {
                break;
            }
        }
        // The app is gone or wants this process gone, even in the middle of a model's work.
        // Cleaning up while the model still computes would crash.
        // SAFETY: ends the process without running anything else.
        unsafe { libc::_exit(0) }
    })?;

    for (ask, samples) in questions {
        let result =
            catch_unwind(AssertUnwindSafe(|| answer(ears, &ask, &samples))).unwrap_or(Err(Fault::Failed));
        write_answer(&mut answers, &Answer { id: ask.id, result })?;
    }
    Ok(())
}

fn answer(ears: &mut impl Ears, ask: &Ask, samples: &[f32]) -> Result<Words, Fault> {
    ears.load(&ask.model, ask.careful)?;
    let Some(how) = &ask.hear else {
        return Ok(Words::default());
    };
    let begun = Instant::now();
    let (text, language) = ears.hear(samples, how)?;
    Ok(Words { text, language, seconds: begun.elapsed().as_secs_f32() })
}

/// Libraries like to print to stdout, which would garble the answers. They get stderr instead.
fn claim_stdout() -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::fd::FromRawFd;
        // SAFETY: plain descriptor calls; the new descriptor belongs to nobody else.
        unsafe {
            let ours = libc::dup(1);
            if ours < 0 || libc::dup2(2, 1) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(File::from_raw_fd(ours))
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::FromRawHandle;
        // SAFETY: plain descriptor calls; the new descriptor is never closed by anybody else.
        unsafe {
            let ours = libc::dup(1);
            if ours < 0 || libc::dup2(2, 1) < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(File::from_raw_handle(libc::get_osfhandle(ours) as _))
        }
    }
}

#[derive(Default)]
struct Engine {
    loaded: Option<Loaded>,
}

struct Loaded {
    path: PathBuf,
    careful: bool,
    /// Holds on to its model.
    session: Session,
    languages: Vec<String>,
    vocabulary: bool,
}

impl Ears for Engine {
    fn load(&mut self, path: &Path, careful: bool) -> Result<(), Fault> {
        if self.loaded.as_ref().is_some_and(|loaded| loaded.path == path && loaded.careful == careful) {
            return Ok(());
        }
        if !crate::vad::processor_is_supported() {
            return Err(Fault::OldProcessor);
        }
        // First the old one out: two models at once may not fit.
        self.loaded = None;
        let backend = if careful { Backend::Cpu } else { Backend::Auto };
        let model =
            Model::load_with(path, &ModelOptions { backend, ..Default::default() }).map_err(fault_of_load)?;
        let session = model
            .session_with(&SessionOptions { n_threads: threads(), ..Default::default() })
            .map_err(fault_of_load)?;
        self.loaded = Some(Loaded {
            path: path.to_path_buf(),
            careful,
            languages: model.capabilities().map(|capabilities| capabilities.languages).unwrap_or_default(),
            vocabulary: model.supports(Feature::Vocabulary),
            session,
        });
        Ok(())
    }

    fn hear(&mut self, samples: &[f32], how: &Hear) -> Result<(String, Option<String>), Fault> {
        let loaded = self.loaded.as_mut().ok_or(Fault::Failed)?;
        let options = RunOptions {
            language: how.language.as_deref().and_then(|wanted| known_language(wanted, &loaded.languages)),
            vocabulary: if loaded.vocabulary { how.vocabulary.clone() } else { Vec::new() },
            ..Default::default()
        };
        match loaded.session.run(samples, &options) {
            Ok(heard) => {
                Ok((without_tags(&heard.text), heard.language.filter(|language| !language.is_empty())))
            }
            // The graphics card is in an unknown state. Only a new process helps, and the app
            // starts one when this one ends.
            Err(error) if error.kind() == ErrorKind::Backend => std::process::abort(),
            // Cut short or going round in circles: what was understood until then still counts.
            Err(error) => match error.partial() {
                Some(heard) if !heard.text.trim().is_empty() => Ok((without_tags(&heard.text), None)),
                _ => Err(Fault::Failed),
            },
        }
    }
}

/// One core stays free for the microphone, the screen and whatever else is running. The threads
/// wait for each other, so without it a single busy app would hold up all of them.
fn threads() -> i32 {
    let free = num_cpus::get().saturating_sub(1);
    num_cpus::get_physical().min(free).clamp(1, MOST_THREADS) as i32
}

fn fault_of_load(error: transcribe_cpp::Error) -> Fault {
    match error.kind() {
        // Out of memory or a busy graphics card says nothing about the file.
        ErrorKind::Backend | ErrorKind::OutOfMemory => Fault::Failed,
        _ => Fault::BrokenModel,
    }
}

/// The model's own spelling of a language: some want "de", others "de-DE".
fn known_language(wanted: &str, known: &[String]) -> Option<String> {
    let base = |code: &str| code.split(['-', '_']).next().unwrap_or(code).to_lowercase();
    let exact = known.iter().find(|code| code.eq_ignore_ascii_case(wanted));
    exact.or_else(|| known.iter().find(|code| base(code) == base(wanted))).cloned()
}

/// Nemotron names the language it heard in the text itself: `<lang-hi>`.
fn without_tags(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("<lang") {
        let Some(length) = rest[start..].find('>') else {
            break;
        };
        clean.push_str(&rest[..start]);
        rest = &rest[start + length + 1..];
    }
    clean.push_str(rest);
    clean.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_match_however_the_model_spells_them() {
        let known = ["en-US", "en-GB", "hi-IN", "de"].map(String::from);
        for (wanted, expected) in [
            ("en-GB", Some("en-GB")),
            ("en", Some("en-US")),
            ("hi", Some("hi-IN")),
            ("de-CH", Some("de")),
            ("xx", None),
        ] {
            assert_eq!(known_language(wanted, &known).as_deref(), expected, "{wanted}");
        }
    }

    #[test]
    fn language_tags_are_not_words() {
        assert_eq!(without_tags("<lang-hi> नमस्ते <lang-en>hello"), "नमस्ते hello");
        assert_eq!(without_tags("a <lang b"), "a <lang b");
    }
}
