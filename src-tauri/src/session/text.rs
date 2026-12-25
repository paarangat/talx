//! From the words heard to the text written: the rules, the writing model, and what to do when
//! the writing model cannot be trusted or reached.

use super::world::World;
use std::time::Duration;
use talx_core::cleanup::{self, Cleaned, Context};
use talx_core::store::Store;
use talx_core::*;
use talx_engine::Transcript;

pub struct Tidied {
    pub cleaned: Cleaned,
    /// Why the writing model's answer is not in the text, when one was wanted.
    pub guard: Option<String>,
}

pub struct Job<'a> {
    pub heard: &'a str,
    pub language: Option<&'a str>,
    pub style: &'a Style,
    pub strength: Strength,
    pub settings: &'a Settings,
}

/// Runs the rules, then the writing model when the strength asks for one. Always returns text:
/// without a usable answer the rules have the last word. `before_model` is called when the slow
/// part begins.
pub async fn tidy(
    world: &dyn World,
    store: &Store,
    job: Job<'_>,
    before_model: impl FnOnce() + Send,
) -> Tidied {
    let words = store.words().unwrap_or_default();
    let snippets = store.snippets().unwrap_or_default();
    // Only looked at when a snippet can use it: the clipboard is none of our business otherwise.
    let clipboard =
        snippets.iter().any(|s| s.write.contains("{clipboard}")).then(|| world.clipboard()).flatten();
    let cx = Context {
        strength: job.strength,
        style: job.style,
        words: &words,
        snippets: &snippets,
        spoken_commands: job.settings.output.spoken_commands,
        language: job.language,
        clipboard: clipboard.as_deref(),
    };
    let rules = cleanup::clean(job.heard, &cx);
    if !matches!(job.strength, Strength::Medium | Strength::Strong) || !rules.has_own_words() {
        return Tidied { cleaned: rules, guard: None };
    }
    let writing = &job.settings.writing;
    if writing.provider.is_none() {
        let why = "No writing model is set up, so Talx used its own rules.";
        return Tidied { cleaned: rules, guard: Some(why.into()) };
    }
    before_model();
    let prompt =
        prompt::cleanup(&rules.text, job.strength, job.style, &words, &writing.instructions, job.language);
    let guard = match ask(world, writing, &prompt).await {
        Err(problem) => format!("{} Talx used its own rules instead.", problem.message),
        Ok(answer) => match guard::check(&rules.text, &answer, job.strength) {
            Err(why) => why,
            Ok(()) => {
                let cleaned = cleanup::with_model_answer(job.heard, &rules, &answer, &cx);
                return Tidied { cleaned, guard: None };
            }
        },
    };
    Tidied { cleaned: rules, guard: Some(guard) }
}

/// The writing model's answer without its small talk. Never waits forever: somebody is looking
/// at an empty text field.
pub async fn ask(
    world: &dyn World,
    writing: &WritingSettings,
    prompt: &prompt::Prompt,
) -> Result<String, Problem> {
    use ProviderId::*;
    let own_computer = matches!(writing.provider, Some(Ollama | LmStudio | LlamaServer | Custom));
    let limit = Duration::from_secs(if own_computer { 90 } else { 30 });
    let answer = tokio::time::timeout(limit, world.write(writing, prompt)).await.unwrap_or_else(|_| {
        Err(talx_engine::problem(ProblemKind::TimedOut, "The writing model took too long to answer."))
    })?;
    let answer = prompt::tidy_answer(&answer);
    if answer.trim().is_empty() {
        return Err(talx_engine::problem(ProblemKind::Unknown, "The writing model gave no answer."));
    }
    Ok(answer)
}

/// One stretch of speech with what became of it. An ordinary dictation has one, keep-listening
/// one per pause.
#[derive(Clone, Debug, Default)]
pub struct Piece {
    pub heard: String,
    pub cleaned: Cleaned,
}

/// Puts pieces together into the one history row they belong to.
pub fn join(pieces: &[Piece]) -> Piece {
    let mut whole = Piece::default();
    for piece in pieces {
        if !whole.heard.is_empty() && !piece.heard.is_empty() {
            whole.heard.push(' ');
        }
        whole.heard.push_str(&piece.heard);

        let all = &mut whole.cleaned;
        if needs_space(&all.text, &piece.cleaned.text) {
            all.text.push(' ');
            all.marks.push(Mark { kind: MarkKind::Same, text: " ".into(), change: None });
        }
        let offset = all.changes.iter().map(|c| c.id + 1).max().unwrap_or(0);
        all.text.push_str(&piece.cleaned.text);
        all.marks.extend(
            piece.cleaned.marks.iter().map(|m| Mark { change: m.change.map(|id| id + offset), ..m.clone() }),
        );
        all.changes.extend(piece.cleaned.changes.iter().map(|c| Change { id: c.id + offset, ..c.clone() }));
        all.used_words.extend(piece.cleaned.used_words.iter().cloned());
        all.used_snippets.extend(piece.cleaned.used_snippets.iter().cloned());
    }
    whole
}

fn needs_space(before: &str, after: &str) -> bool {
    !before.is_empty()
        && !after.is_empty()
        && !before.ends_with(char::is_whitespace)
        && !after.starts_with(char::is_whitespace)
}

/// Fills in what the engine and the rules found out.
pub fn fill(
    row: &mut DictationDetail,
    whole: Piece,
    engine: &Transcript,
    place: Place,
    guard: Option<String>,
) {
    let d = &mut row.dictation;
    d.raw = whole.heard;
    d.words = cleanup::count_words(&whole.cleaned.text);
    d.text = whole.cleaned.text;
    if !engine.engine.is_empty() {
        d.engine = engine.engine.clone();
    }
    if engine.language.is_some() {
        d.language = engine.language.clone();
    }
    d.engine_place = place;
    d.status = DictationStatus::Done;
    d.problem = None;
    row.marks = whole.cleaned.marks;
    row.changes = whole.cleaned.changes;
    row.guard = guard;
}

/// What a person reads when text ended on the clipboard instead of in their app.
pub fn copied_because(kind: ProblemKind) -> Problem {
    let why = match kind {
        ProblemKind::PasteBlocked => "Talx is not allowed to write into this app yet.",
        ProblemKind::SecureField => "This is a password field, so Talx did not write into it.",
        ProblemKind::ElevatedWindow => "This app runs as administrator, so Talx cannot write into it.",
        _ => "Talx could not write into this app.",
    };
    talx_engine::problem(kind, format!("{why} Your text is on the clipboard."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(heard: &str, text: &str) -> Piece {
        let marks = vec![
            Mark { kind: MarkKind::Removed, text: "um ".into(), change: Some(0) },
            Mark { kind: MarkKind::Same, text: text.into(), change: None },
        ];
        let changes = vec![Change {
            id: 0,
            reason: ChangeReason::Filler,
            before: "um".into(),
            after: String::new(),
            count: 1,
        }];
        Piece {
            heard: heard.into(),
            cleaned: Cleaned { text: text.into(), marks, changes, ..Cleaned::default() },
        }
    }

    #[test]
    fn joined_pieces_keep_their_marks_apart() {
        let whole =
            join(&[piece("um hello", "Hello."), piece("um next", "Next."), piece("um line", "\nLine.")]);
        assert_eq!(whole.cleaned.text, "Hello. Next.\nLine.");
        let written: String = whole
            .cleaned
            .marks
            .iter()
            .filter(|m| m.kind != MarkKind::Removed)
            .map(|m| m.text.as_str())
            .collect();
        assert_eq!(written, whole.cleaned.text, "the marks must add up to the text");
        let ids: Vec<_> = whole.cleaned.changes.iter().map(|c| c.id).collect();
        assert_eq!(ids, [0, 1, 2], "putting one change back must not touch another piece");
        assert_eq!(whole.cleaned.marks.iter().filter_map(|m| m.change).collect::<Vec<_>>(), ids);
    }
}
