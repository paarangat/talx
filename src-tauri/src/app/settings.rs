//! What the interface wants to save, made safe. Numbers are brought into range without a word;
//! anything a person typed and got wrong is said.

use super::PLATFORM;
use std::path::Path;
use talx_core::*;
use talx_engine::problem;

const TEXT_SCALES: [f32; 3] = [1.0, 1.15, 1.3];

/// Returns the settings as they will be stored. Shortcuts that did not change are not judged:
/// an old one must never keep somebody from saving something else.
pub fn checked(mut s: Settings, before: &Settings) -> Result<Settings, Problem> {
    s.general.typing_wpm = s.general.typing_wpm.clamp(10, 250);
    let distance = |scale: &f32| (scale - s.appearance.text_scale).abs();
    // "Not a number" is as far from one as from the others, so it becomes the normal size.
    s.appearance.text_scale =
        TEXT_SCALES.into_iter().reduce(|a, b| if distance(&b) < distance(&a) { b } else { a }).unwrap_or(1.0);

    let capture = &mut s.capture;
    capture.microphone = capture.microphone.take().filter(|id| !id.is_empty());
    capture.stop_after_silence_secs = capture.stop_after_silence_secs.min(600);
    capture.pause_writes_after_ms = capture.pause_writes_after_ms.clamp(400, 10_000);
    capture.sound_volume =
        if capture.sound_volume.is_nan() { 0.5 } else { capture.sound_volume.clamp(0.0, 1.0) };
    s.speech.keep_ready_minutes = s.speech.keep_ready_minutes.min(24 * 60);
    clean_list(&mut s.speech.languages);
    clean_list(&mut s.privacy.private_apps);

    s.writing.base_url = s.writing.base_url.trim().to_string();
    let address = &s.writing.base_url;
    let web = ["http://", "https://"].iter().any(|start| address.to_ascii_lowercase().starts_with(start));
    if !address.is_empty() && !web && *address != before.writing.base_url {
        let message = "This address does not look right. It should start with http:// or https://.";
        return Err(problem(ProblemKind::Unknown, message));
    }

    s.notes.markdown_folder = s.notes.markdown_folder.take().filter(|folder| !folder.trim().is_empty());
    if s.notes.markdown_folder.as_ref().is_some_and(|folder| !Path::new(folder).is_absolute()) {
        return Err(problem(ProblemKind::Unknown, "Choose a folder on this computer for your notes."));
    }

    for (action, keys) in all(&s.shortcuts) {
        let changed = all(&before.shortcuts).iter().any(|(a, old)| *a == action && *old != keys);
        if changed && !keys.is_empty() {
            let check = shortcuts::check(keys, PLATFORM, &others(&s.shortcuts, action).unwrap_or_default());
            if !check.ok {
                let reason = check.reason.unwrap_or_else(|| "Talx cannot use this shortcut.".into());
                return Err(problem(ProblemKind::Unknown, reason));
            }
        }
    }
    Ok(s)
}

fn clean_list(list: &mut Vec<String>) {
    let mut seen = Vec::new();
    for entry in list.drain(..) {
        let entry = entry.trim().to_string();
        if !entry.is_empty() && !seen.contains(&entry) {
            seen.push(entry);
        }
    }
    *list = seen;
}

/// Name on the wire and keys.
fn all(s: &ShortcutSettings) -> [(&'static str, &str); 5] {
    [
        ("dictate", &s.dictate),
        ("editSelection", &s.edit_selection),
        ("pasteLast", &s.paste_last),
        ("quickNote", &s.quick_note),
        ("cancel", &s.cancel),
    ]
}

/// The shortcuts of all other actions, with what they do in words. `None` for an unknown action.
pub fn others<'a>(s: &'a ShortcutSettings, action: &str) -> Option<Vec<(&'static str, &'a str)>> {
    let all = all(s);
    all.iter().any(|(name, _)| *name == action).then(|| {
        let others = all.into_iter().filter(|(name, keys)| *name != action && !keys.is_empty());
        others.map(|(name, keys)| (in_words(name), keys)).collect()
    })
}

fn in_words(action: &str) -> &'static str {
    match action {
        "dictate" => "dictating",
        "editSelection" => "editing the selected text",
        "pasteLast" => "pasting the last text",
        "quickNote" => "a new note",
        _ => "cancelling",
    }
}

/// Keys that are new in `after`, whoever uses them.
pub fn changed_shortcuts<'a>(before: &ShortcutSettings, after: &'a ShortcutSettings) -> Vec<&'a str> {
    let old = all(before);
    let new = all(after).into_iter().map(|(_, keys)| keys);
    new.filter(|keys| !keys.is_empty() && !old.iter().any(|(_, o)| o == keys)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(change: impl FnOnce(&mut Settings)) -> Result<Settings, Problem> {
        let before = Settings::default();
        let mut wanted = before.clone();
        change(&mut wanted);
        checked(wanted, &before)
    }

    #[test]
    fn the_defaults_pass_unchanged() {
        assert_eq!(saved(|_| {}).unwrap(), Settings::default());
    }

    #[test]
    fn numbers_come_back_in_range() {
        let s = saved(|s| {
            s.appearance.text_scale = 1.2;
            s.capture.sound_volume = 7.0;
            s.capture.stop_after_silence_secs = u32::MAX;
            s.capture.pause_writes_after_ms = 0;
            s.general.typing_wpm = 0;
        })
        .unwrap();
        assert_eq!(s.appearance.text_scale, 1.15);
        assert_eq!(s.capture.sound_volume, 1.0);
        // Multiplied by a thousand later.
        assert!(s.capture.stop_after_silence_secs < u32::MAX / 1000);
        assert_eq!(s.capture.pause_writes_after_ms, 400);
        assert_eq!(s.general.typing_wpm, 10, "time saved divides by this");

        let s = saved(|s| (s.appearance.text_scale, s.capture.sound_volume) = (f32::NAN, f32::NAN)).unwrap();
        assert_eq!((s.appearance.text_scale, s.capture.sound_volume), (1.0, 0.5));
    }

    #[test]
    fn lists_lose_blanks_and_doubles() {
        let s =
            saved(|s| s.speech.languages = vec![" en".into(), "".into(), "hi".into(), "en".into()]).unwrap();
        assert_eq!(s.speech.languages, ["en", "hi"]);
    }

    #[test]
    fn mistakes_in_typed_fields_are_said() {
        assert!(saved(|s| s.writing.base_url = "file:///etc/passwd".into()).is_err());
        assert!(saved(|s| s.writing.base_url = " http://localhost:11434 ".into()).is_ok());
        assert!(saved(|s| s.notes.markdown_folder = Some("notes".into())).is_err());
        assert_eq!(
            saved(|s| s.notes.markdown_folder = Some(" ".into())).unwrap().notes.markdown_folder,
            None
        );
    }

    #[test]
    fn two_actions_cannot_share_a_shortcut() {
        assert!(saved(|s| s.shortcuts.quick_note = s.shortcuts.dictate.clone()).is_err());
        assert!(saved(|s| s.shortcuts.dictate = String::new()).is_ok(), "no shortcut is a choice");
        // Swapping two is fine, although each new one is an old one of the other.
        let swapped = saved(|s| std::mem::swap(&mut s.shortcuts.dictate, &mut s.shortcuts.paste_last));
        assert!(swapped.is_ok(), "{swapped:?}");
    }
}
