//! Notes: adding spoken words to one, and the folder of Markdown files that mirrors them.

use serde_json::{json, Value};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use talx_core::store::{Store, StoreError};
use talx_core::{Note, NoteSave, Settings};

/// Adds paragraphs to the end of a note. A note without a title is named after its first words.
/// A note that was deleted in the meantime does not swallow the words: they get a new one.
pub fn append(store: &Store, note_id: &str, text: &str) -> Result<Note, StoreError> {
    let note = match store.note(note_id) {
        Ok(note) => note,
        Err(StoreError::NotFound) => store.create_note("", "", "")?,
        Err(e) => return Err(e),
    };
    let title = if note.title.trim().is_empty() { title_from(text) } else { note.title };
    store.save_note(&NoteSave {
        id: note.id,
        title,
        doc: append_to_doc(&note.doc, text),
        markdown: append_to_markdown(&note.markdown, text),
    })
}

/// The first words, up to a sensible length, without the punctuation at the end.
pub fn title_from(text: &str) -> String {
    const LONGEST: usize = 48;
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default();
    let sentence = line.split_inclusive(['.', '?', '!', '。', '？', '！', '।']).next().unwrap_or(line);
    let mut title = String::new();
    for word in sentence.split_whitespace().take(8) {
        if !title.is_empty() && title.chars().count() + word.chars().count() >= LONGEST {
            break;
        }
        if !title.is_empty() {
            title.push(' ');
        }
        title.push_str(word);
    }
    // Text without spaces, such as Japanese, arrives as one word.
    let title: String = title.chars().take(LONGEST).collect();
    title.trim_end_matches(|c: char| !c.is_alphanumeric()).to_string()
}

fn paragraphs(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n').map(str::trim).filter(|p| !p.is_empty())
}

fn append_to_markdown(markdown: &str, text: &str) -> String {
    let added = paragraphs(text).collect::<Vec<_>>().join("\n\n");
    match markdown.trim_end() {
        "" => added,
        before => format!("{before}\n\n{added}"),
    }
}

/// `doc` is a TipTap document. One that cannot be read is replaced only when it is empty;
/// otherwise the words go into the Markdown alone and the document stays untouched.
fn append_to_doc(doc: &str, text: &str) -> String {
    let mut root = if doc.trim().is_empty() {
        json!({ "type": "doc", "content": [] })
    } else {
        match serde_json::from_str(doc) {
            Ok(root) => root,
            Err(_) => return doc.to_string(),
        }
    };
    let added =
        paragraphs(text).map(|p| json!({ "type": "paragraph", "content": [{ "type": "text", "text": p }] }));
    let Some(object) = root.as_object_mut() else { return doc.to_string() };
    match object.entry("content").or_insert_with(|| json!([])) {
        Value::Array(content) => {
            // The editor keeps an empty paragraph at the end for the cursor.
            while content.last().is_some_and(is_empty_paragraph) {
                content.pop();
            }
            content.extend(added);
        }
        _ => return doc.to_string(),
    }
    root.to_string()
}

fn is_empty_paragraph(node: &Value) -> bool {
    node["type"] == "paragraph" && node["content"].as_array().is_none_or(Vec::is_empty)
}

// ───────────────────────────── The Markdown folder ─────────────────────────────

/// Brings the note's file up to date when somebody wants files. A folder that is away, such as an
/// unplugged disk, only costs the copy.
pub fn keep_file(settings: &Settings, note: &Note) {
    if let Some(folder) = &settings.notes.markdown_folder {
        if let Err(e) = mirror(Path::new(folder), note) {
            log::warn!("could not write a note as a file: {}", e.kind());
        }
    }
}

const ID_LINE: &str = "talx-id: ";

/// Writes the note into `folder`. Only ever replaces files that carry this note's id, so nothing
/// that belongs to somebody else is overwritten. Also follows a new title.
pub fn mirror(folder: &Path, note: &Note) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let name = file_name(&note.title);
    let old = find(folder, &note.id, &name)?;
    let wanted = (0..)
        .map(|n| if n == 0 { format!("{name}.md") } else { format!("{name} {}.md", n + 1) })
        .map(|file| folder.join(file))
        .find(|path| old.as_ref() == Some(path) || !path.exists())
        .unwrap_or_else(|| folder.join(format!("{}.md", note.id)));
    // Written next to it and moved into place, so a full disk never leaves half a note.
    let draft = folder.join(format!(".{}.tmp", note.id));
    fs::write(&draft, with_front_matter(note))?;
    if let Err(e) = fs::rename(&draft, &wanted) {
        let _ = fs::remove_file(&draft);
        return Err(e);
    }
    if let Some(old) = old.filter(|old| *old != wanted) {
        fs::remove_file(old)?;
    }
    Ok(wanted)
}

/// Removes the file of a deleted note, if Talx wrote one.
pub fn unmirror(folder: &Path, note_id: &str) -> io::Result<()> {
    match find(folder, note_id, "")? {
        Some(path) => fs::remove_file(path),
        None => Ok(()),
    }
}

/// Looks at `likely` first, so a long folder is not searched at every key stroke.
fn find(folder: &Path, note_id: &str, likely: &str) -> io::Result<Option<PathBuf>> {
    let wanted = format!("{ID_LINE}{note_id}");
    let likely = folder.join(format!("{likely}.md"));
    if front_matter_has(&likely, &wanted) {
        return Ok(Some(likely));
    }
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.extension().is_some_and(|e| e == "md") && front_matter_has(&path, &wanted) {
            return Ok(Some(path));
        }
    }
    Ok(None)
}

/// Reads only the head of the file: the folder may be somebody's whole collection of notes.
fn front_matter_has(path: &Path, line: &str) -> bool {
    use io::{BufRead, BufReader};
    let Ok(file) = fs::File::open(path) else { return false };
    let mut lines = BufReader::new(file).lines().take(12).map_while(Result::ok);
    lines.next().is_some_and(|first| first == "---") && lines.take_while(|l| l != "---").any(|l| l == line)
}

/// The note as a file: title and id at the top, then the text.
pub fn with_front_matter(note: &Note) -> String {
    let title = Value::String(note.title.clone());
    format!("---\ntitle: {title}\n{ID_LINE}{}\n---\n\n{}\n", note.id, note.markdown.trim_end())
}

/// A name every system accepts, still recognisable as the title.
fn file_name(title: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| if c.is_control() || r#"/\:*?"<>|#^[]"#.contains(c) { ' ' } else { c })
        .collect();
    // 255 bytes is the limit nearly everywhere; leave room for " 12.md".
    const LONGEST: usize = 120;
    let mut name = String::new();
    for word in clean.split_whitespace() {
        if name.is_empty() {
            // A Japanese title has no spaces, so its only word can be too long.
            name.push_str(&word[..word.floor_char_boundary(LONGEST)]);
        } else if name.len() + word.len() < LONGEST {
            name.push(' ');
            name.push_str(word);
        } else {
            break;
        }
    }
    let name = name.trim_matches(['.', ' ']);
    let stem = name.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    match name {
        "" => "Untitled note".into(),
        _ if device => format!("{name} note"),
        _ => name.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);
    impl Folder {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("talx-notes-{}", talx_core::new_id()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> = fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn note(id: &str, title: &str, markdown: &str) -> Note {
        Note {
            id: id.into(),
            title: title.into(),
            doc: String::new(),
            markdown: markdown.into(),
            created_at: 0,
            updated_at: 0,
            pinned: false,
            recordings: vec![],
        }
    }

    #[test]
    fn a_mirror_never_touches_files_it_did_not_write() {
        let f = Folder::new();
        fs::write(f.0.join("Plans.md"), "mine").unwrap();
        fs::write(f.0.join("Plans 2.md"), "---\ntitle: x\n---\nalso mine, it says talx-id: a\ntalx-id: a\n")
            .unwrap();
        mirror(&f.0, &note("a", "Plans", "one")).unwrap();
        mirror(&f.0, &note("a", "Plans", "two")).unwrap();
        assert_eq!(f.names(), ["Plans 2.md", "Plans 3.md", "Plans.md"]);
        assert_eq!(fs::read_to_string(f.0.join("Plans.md")).unwrap(), "mine");
        assert!(fs::read_to_string(f.0.join("Plans 3.md")).unwrap().ends_with("---\n\ntwo\n"));

        unmirror(&f.0, "a").unwrap();
        assert_eq!(f.names(), ["Plans 2.md", "Plans.md"]);
    }

    #[test]
    fn a_new_title_moves_the_file() {
        let f = Folder::new();
        mirror(&f.0, &note("a", "Before", "text")).unwrap();
        mirror(&f.0, &note("b", "Before", "other")).unwrap();
        mirror(&f.0, &note("a", "After: \"now\"\nand", "text")).unwrap();
        assert_eq!(f.names(), ["After now and.md", "Before 2.md"]);
        assert!(find(&f.0, "a", "").unwrap().is_some(), "a quoted title must not hide the id");
    }

    #[test]
    fn file_names_are_safe_everywhere() {
        for (title, name) in [
            ("../../etc/passwd", "etc passwd"),
            ("What? Now: yes/no", "What Now yes no"),
            ("", "Untitled note"),
            ("...", "Untitled note"),
            ("con", "con note"),
            ("COM1.txt", "COM1.txt note"),
            ("Dienstag über Käse", "Dienstag über Käse"),
        ] {
            assert_eq!(file_name(title), name, "{title:?}");
        }
        assert!(file_name(&"word ".repeat(200)).len() <= 120);
        assert_eq!(file_name(&"語".repeat(80)), "語".repeat(40));
    }

    #[test]
    fn spoken_words_are_added_below_what_is_there() {
        let doc = r#"{"type":"doc","content":[{"type":"heading","content":[{"type":"text","text":"A"}]},{"type":"paragraph"}]}"#;
        let root: Value = serde_json::from_str(&append_to_doc(doc, "One.\nTwo \"quoted\".")).unwrap();
        let content = root["content"].as_array().unwrap();
        assert_eq!(content.len(), 3, "heading, then two paragraphs in place of the empty one");
        assert_eq!(content[2]["content"][0]["text"], "Two \"quoted\".");
        assert_eq!(append_to_doc("not json", "x"), "not json", "never throw a document away");
        assert_eq!(append_to_markdown("# A\n", "One.\nTwo."), "# A\n\nOne.\n\nTwo.");
    }

    #[test]
    fn titles_come_from_the_first_words() {
        assert_eq!(title_from("Call the bank. Then lunch."), "Call the bank");
        assert_eq!(
            title_from("\n  so we should think about what comes next after the launch party"),
            "so we should think about what comes next"
        );
        assert_eq!(title_from("…"), "");
        assert_eq!(title_from(&"語".repeat(80)).chars().count(), 48);
    }
}
