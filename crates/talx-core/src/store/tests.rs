use super::*;
use crate::*;
use rusqlite::params;

const HOUR: i64 = 60 * 60 * 1000;
const DAY: i64 = 24 * HOUR;

fn said(id: &str, at: i64, heard: &str, text: &str) -> DictationDetail {
    let (marks, changes) = marks::compare(heard, text);
    DictationDetail {
        dictation: Dictation {
            id: id.into(),
            created_at: at,
            duration_ms: 6_000,
            raw: heard.into(),
            text: text.into(),
            words: cleanup::count_words(text),
            status: DictationStatus::Done,
            problem: None,
            app: Some(AppRef { id: "com.apple.mail".into(), name: "Mail".into() }),
            style_id: Some("email".into()),
            strength: Strength::Light,
            engine: "Parakeet v3".into(),
            engine_place: Place::Device,
            language: Some("en".into()),
            delivery: Delivery::Pasted,
            levels: vec![0, 128, 255],
            has_audio: true,
            note_id: None,
        },
        marks,
        changes,
        guard: None,
    }
}

fn find(store: &Store, text: &str) -> Vec<String> {
    let q = DictationQuery { text: text.into(), before: None, since: None, limit: 50 };
    store.dictations(&q).unwrap().into_iter().map(|d| d.id).collect()
}

fn privacy(history: HistoryRetention, audio: AudioRetention) -> PrivacySettings {
    PrivacySettings { history, audio, private_apps: vec![], private_mode: false }
}
const KEEP: fn() -> PrivacySettings = || privacy(HistoryRetention::Forever, AudioRetention::Forever);

fn folder_contains(dir: &Path, needle: &str) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| std::fs::read(p).unwrap().windows(needle.len()).any(|w| w == needle.as_bytes()))
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

fn old_database(dir: &Path) {
    let old = Connection::open(dir.join(FILE)).unwrap();
    old.execute_batch(
        "CREATE TABLE transcriptions (id TEXT PRIMARY KEY, created_at INTEGER NOT NULL, original_text TEXT NOT NULL,
           polished_text TEXT NOT NULL, word_count INTEGER NOT NULL, duration_secs INTEGER NOT NULL);
         CREATE INDEX idx_transcriptions_created_at ON transcriptions (created_at DESC);
         CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )
    .unwrap();
    for (id, at, heard, written) in [
        ("a", 1_760_000_000_000i64, "um send the the invoice", "Send the invoice."),
        ("b", 1_760_000_100_000, "naïve café plan", ""),
        ("c", 1_760_100_000_000, "नमस्ते दुनिया", "नमस्ते दुनिया"),
    ] {
        old.execute(
            "INSERT INTO transcriptions VALUES (?1, ?2, ?3, ?4, 4, 3)",
            params![id, at, heard, written],
        )
        .unwrap();
    }
    for (key, value) in [
        ("talx:language", "hi"),
        ("talx:restore-clipboard", "false"),
        ("talx:input-device", "Yeti Nano"),
        ("talx:dictionary", r#"["Priya", "kubectl", "priya", 7]"#),
        ("api_key:groq", "gsk_speech_secret"),
        ("api_key:llm_groq", "gsk_writing_secret"),
        ("api_key:llm_openai", "sk-openai-secret"),
    ] {
        old.execute("INSERT INTO settings VALUES (?1, ?2)", [key, value]).unwrap();
    }
}

#[test]
fn an_old_database_moves_in_with_everything() {
    let dir = tempfile::tempdir().unwrap();
    old_database(dir.path());
    let store = Store::open(dir.path()).unwrap();

    assert_eq!(find(&store, ""), ["c", "b", "a"]);
    let a = store.dictation("a").unwrap();
    assert_eq!(a.dictation.text, "Send the invoice.");
    assert_eq!((a.dictation.duration_ms, a.dictation.words), (3_000, 3));
    assert_eq!(marks::heard_of(&a.marks), "um send the the invoice");
    assert_eq!(marks::text_of(&a.marks), "Send the invoice.");
    assert!(!a.changes.is_empty());
    assert_eq!(store.dictation("b").unwrap().dictation.text, "naïve café plan");
    assert_eq!(find(&store, "cafe"), ["b"]);
    assert_eq!(store.stats(40).unwrap().total_words, 8);

    let s = store.settings();
    assert_eq!(s.speech.languages, ["hi"]);
    assert!(!s.output.restore_clipboard && !s.onboarding_done);
    assert_eq!(s.capture.microphone.as_deref(), Some("Yeti Nano"));
    assert_eq!((s.speech.place, s.speech.cloud_provider), (Place::Cloud, ProviderId::Groq));
    assert_eq!(s.writing.provider, Some(ProviderId::Groq));
    let words: Vec<String> = store.words().unwrap().into_iter().map(|w| w.word).collect();
    assert_eq!(words, ["kubectl", "Priya"]);

    // The backup is the old database as it was.
    let backup = Connection::open(dir.path().join("talx.db.before-1.0")).unwrap();
    let rows: i64 = backup.query_row("SELECT count(*) FROM transcriptions", [], |r| r.get(0)).unwrap();
    assert_eq!(rows, 3);
    drop(backup);

    // Keys can be read until the keychain has them, also after a restart; then they are gone
    // from every file.
    drop(store);
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(find(&store, "").len(), 3);
    let mut keys: Vec<_> = store.old_keys().unwrap().into_iter().map(|k| (k.provider, k.key)).collect();
    keys.sort_by(|a, b| a.1.cmp(&b.1));
    assert_eq!(
        keys,
        [(ProviderId::Groq, "gsk_speech_secret".into()), (ProviderId::Openai, "sk-openai-secret".into())]
    );
    store.forget_old_keys().unwrap();
    assert!(store.old_keys().unwrap().is_empty());
    for secret in ["gsk_speech_secret", "gsk_writing_secret", "sk-openai-secret"] {
        assert_eq!(folder_contains(dir.path(), secret), Vec::<String>::new(), "{secret}");
    }
    let backup = Connection::open(dir.path().join("talx.db.before-1.0")).unwrap();
    assert_eq!(
        backup.query_row("SELECT count(*) FROM transcriptions", [], |r| r.get::<_, i64>(0)).unwrap(),
        3
    );
}

#[test]
fn erasing_leaves_nothing_in_any_file() {
    let dir = tempfile::tempdir().unwrap();
    old_database(dir.path());
    let store = Store::open(dir.path()).unwrap();
    for n in 0..200 {
        store
            .put_dictation(&said(
                &format!("d{n}"),
                now_ms(),
                "the xylophonesecret thing",
                "The xylophonesecret thing",
            ))
            .unwrap();
    }
    store.create_note("xylophonesecret", "{}", "about xylophonesecret").unwrap();
    store.save_word(&words::blank("Xylophonesecret")).unwrap();
    let mut settings = store.settings();
    settings.general.typing_wpm = 55;
    store.save_settings(&settings).unwrap();
    assert!(!folder_contains(dir.path(), "xylophonesecret").is_empty());

    store.erase_everything().unwrap();
    for word in ["ylophonesecret", "invoice", "gsk_", "Priya"] {
        assert_eq!(folder_contains(dir.path(), word), Vec::<String>::new(), "{word}");
    }
    assert!(
        find(&store, "").is_empty()
            && store.notes("").unwrap().is_empty()
            && store.words().unwrap().is_empty()
    );
    assert_eq!(store.stats(40).unwrap().total_words, 0);
    assert_eq!(store.styles().unwrap().len(), 4);
    assert_eq!(store.settings().general.typing_wpm, 55);
    store.put_dictation(&said("new", now_ms(), "still works", "Still works")).unwrap();
    assert_eq!(find(&store, "works"), ["new"]);
}

#[test]
fn a_damaged_file_is_moved_aside_and_what_is_readable_carried_over() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let store = Store::open(dir.path()).unwrap();
    for n in 0..400 {
        store
            .put_dictation(&said(
                &format!("d{n}"),
                n * DAY,
                &format!("number {n} {}", "and so on ".repeat(40)),
                "kept",
            ))
            .unwrap();
    }
    store.save_word(&words::blank("Priya")).unwrap();
    legacy::empty_log(&store.lock()).unwrap();
    drop(store);

    // A few broken pages in the middle, where the dictations are.
    let mut bytes = std::fs::read(&path).unwrap();
    let middle = bytes.len() / 2 / 4096 * 4096;
    bytes[middle..middle + 3 * 4096].fill(0xA5);
    std::fs::write(&path, &bytes).unwrap();
    let store = Store::open(dir.path()).unwrap();
    let left = store.lock().query_row("SELECT count(*) FROM dictations", [], |r| r.get::<_, i64>(0)).unwrap();
    assert!((200..400).contains(&left), "{left}");
    assert_eq!(store.words().unwrap().len(), 1);
    let aside = store.meta("damaged").unwrap();
    assert_eq!(std::fs::read(dir.path().join(aside)).unwrap().len(), bytes.len());
    drop(store);

    // Not a database at all.
    std::fs::write(&path, "this is not a database, it only has its name".repeat(200)).unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert!(find(&store, "").is_empty());
    store.put_dictation(&said("x", 1, "a", "a")).unwrap();
}

#[test]
fn search_finds_what_people_type() {
    let store = Store::open_in_memory().unwrap();
    for (n, (id, text)) in [
        ("cafe", "Meet me at the Café tomorrow, it's 3.5% cheaper"),
        ("hindi", "मैं कल दिल्ली जाऊँगा"),
        ("chinese", "我们明天三点在咖啡馆见面"),
        ("japanese", "コーヒーを飲みましょう"),
        ("thai", "พรุ่งนี้เจอกัน"),
        ("arabic", "نلتقي غدا في المقهى"),
        ("decomposed", "re\u{301}sume\u{301} attached 👍"),
        ("kube", "Restart kubectl before noon"),
    ]
    .into_iter()
    .enumerate()
    {
        store.put_dictation(&said(id, n as i64, text, text)).unwrap();
    }
    for (query, hits) in [
        ("cafe", vec!["cafe"]),
        ("CAFÉ tom", vec!["cafe"]),
        ("tom caf", vec!["cafe"]),
        ("it's", vec!["cafe"]),
        ("3.5%", vec!["cafe"]),
        ("cafe noon", vec![]),
        ("resume", vec!["decomposed"]),
        ("👍", vec!["decomposed"]),
        ("दिल्ली", vec!["hindi"]),
        ("दिल", vec!["hindi"]),
        ("咖啡", vec!["chinese"]),
        ("ヒー", vec!["japanese"]),
        ("เจอ", vec!["thai"]),
        ("المقهى", vec!["arabic"]),
        ("bectl", vec!["kube"]),
        ("before NOT noon", vec![]),
        ("\"", vec![]),
        ("kubectl\" OR *", vec![]),
        ("kubectl\" *", vec!["kube"]),
        ("100%_", vec![]),
        ("  ", vec!["kube", "decomposed", "arabic", "thai", "japanese", "chinese", "hindi", "cafe"]),
    ] {
        assert_eq!(find(&store, query), hits, "{query:?}");
    }
    let page = DictationQuery { text: "e".into(), before: Some(6), since: Some(0), limit: 1 };
    assert_eq!(store.dictations(&page).unwrap()[0].id, "cafe");
}

#[test]
fn deleting_can_be_undone_for_ten_minutes_and_days_keep_their_words() {
    let store = Store::open_in_memory().unwrap();
    let now = now_ms();
    for id in ["a", "b"] {
        store.put_dictation(&said(id, now, "one two three", "one two three")).unwrap();
    }
    store.delete_dictations(&["a".into(), "b".into()]).unwrap();
    assert!(
        find(&store, "").is_empty()
            && find(&store, "two").is_empty()
            && store.last_dictation().unwrap().is_none()
    );
    assert_eq!(store.sweep(&KEEP(), now + 5 * 60_000).unwrap(), Vec::<String>::new());
    store.restore_dictations(&["a".into()]).unwrap();
    assert_eq!(store.sweep(&KEEP(), now + 11 * 60_000).unwrap(), ["b"]);
    assert_eq!(find(&store, "two"), ["a"]);
    assert!(matches!(store.dictation("b"), Err(StoreError::NotFound)));
    let stats = store.stats(40).unwrap();
    assert_eq!((stats.total_words, stats.streak), (6, 1));
}

#[test]
fn writing_a_dictation_again_corrects_its_day() {
    let store = Store::open_in_memory().unwrap();
    let at = 1_760_000_000_000;
    let mut d = said("a", at, "one two three four", "one two three four");
    d.dictation.status = DictationStatus::Pending;
    store.put_dictation(&d).unwrap();
    assert_eq!(store.pending_dictations().unwrap().len(), 1);
    assert!(store.days("2025-01-01", "2026-01-01").unwrap().is_empty());
    d.dictation.status = DictationStatus::Done;
    store.put_dictation(&d).unwrap();
    store.put_dictation(&d).unwrap();
    store.put_dictation(&said("a", at, "one two", "one two")).unwrap();
    let day = &store.days("2025-01-01", "2026-01-01").unwrap()[0];
    assert_eq!((day.words, day.dictations, day.seconds), (2, 1, 6));
    assert!(store.pending_dictations().unwrap().is_empty());
}

#[test]
fn retention_never_takes_words_that_were_not_written_yet() {
    let store = Store::open_in_memory().unwrap();
    let now = 1_800_000_000_000;
    let put = |id: &str, age: i64, status| {
        let mut d = said(id, now - age, "x y z", "x y z");
        d.dictation.status = status;
        store.put_dictation(&d).unwrap();
    };
    put("new", HOUR, DictationStatus::Done);
    put("old", 8 * DAY, DictationStatus::Done);
    put("failed", 2 * HOUR, DictationStatus::Failed);
    put("failed-old", 2 * DAY, DictationStatus::Failed);
    put("pending-old", 100 * DAY, DictationStatus::Pending);

    let sweep = |history, audio| {
        let mut ids = store.sweep(&privacy(history, audio), now).unwrap();
        ids.sort();
        ids
    };
    assert_eq!(sweep(HistoryRetention::Forever, AudioRetention::Days7), ["old"]);
    assert_eq!(sweep(HistoryRetention::Forever, AudioRetention::Days7), Vec::<String>::new());
    assert_eq!(sweep(HistoryRetention::Days7, AudioRetention::UntilWritten), ["new"]);
    assert_eq!(find(&store, ""), ["new", "failed", "failed-old", "pending-old"]);
    assert_eq!(sweep(HistoryRetention::Nothing, AudioRetention::UntilWritten), ["failed-old"]);
    assert_eq!(find(&store, ""), ["failed", "pending-old"]);
    assert_eq!(store.stats(40).unwrap().total_words, 6);
}

#[test]
fn clearing_history_forgets_words_at_once_and_audio_at_the_next_sweep() {
    let store = Store::open_in_memory().unwrap();
    store.put_dictation(&said("a", now_ms(), "secret words", "secret words")).unwrap();
    store.clear_history().unwrap();
    store.restore_dictations(&["a".into()]).unwrap();
    assert!(find(&store, "secret").is_empty() && find(&store, "").is_empty());
    let left: String =
        store.lock().query_row("SELECT raw || text FROM dictations", [], |r| r.get(0)).unwrap();
    assert_eq!(left, "");
    assert_eq!(store.sweep(&KEEP(), now_ms()).unwrap(), ["a"]);
    assert_eq!(store.stats(40).unwrap().total_words, 2);
}

#[test]
fn changes_can_be_put_back_and_edits_suggest_words() {
    let store = Store::open_in_memory().unwrap();
    store.put_dictation(&said("a", now_ms(), "um ask pria about it", "ask pria about it")).unwrap();
    let d = store.put_back("a", 1).unwrap();
    assert_eq!(
        (d.dictation.text.as_str(), d.dictation.words, d.changes.len()),
        ("um ask pria about it", 5, 0)
    );
    assert_eq!(store.put_back("a", 1).unwrap(), store.dictation("a").unwrap());
    assert_eq!(store.suggest_word("a").unwrap(), None);

    let d = store.set_dictation_text("a", "um ask Priya about it").unwrap();
    assert_eq!(marks::heard_of(&d.marks), "um ask pria about it");
    assert_eq!(find(&store, "priya"), ["a"]);
    let (heard, word) = store.suggest_word("a").unwrap().unwrap();
    assert_eq!((heard.as_str(), word.as_str()), ("pria", "Priya"));
    let taught = store.teach_word(&heard, &word).unwrap();
    assert!(taught.learned && taught.heard == ["pria"]);
    assert_eq!(store.suggest_word("a").unwrap(), None);
}

#[test]
fn notes_and_their_recordings() {
    let store = Store::open_in_memory().unwrap();
    let a = store.create_note("Plan", "{}", "# Plan\n\n- [ ] Call **Ana**\n---\n1. Buy `milk`").unwrap();
    let b = store.create_note("Ideas", "", "").unwrap();
    let recording = NoteRecording {
        id: "r".into(),
        created_at: 5,
        duration_ms: 1000,
        levels: vec![1, 2],
        has_audio: true,
        transcript: "call ana".into(),
    };
    store.add_note_recording(&a.id, &recording).unwrap();
    store
        .add_note_recording(&a.id, &NoteRecording { transcript: "Call Ana".into(), ..recording.clone() })
        .unwrap();
    assert!(matches!(store.add_note_recording("nope", &recording), Err(StoreError::NotFound)));
    // The same recording also exists as a dictation.
    store.put_dictation(&said("r", now_ms(), "call ana", "Call Ana")).unwrap();

    store.pin_note(&b.id, true).unwrap();
    let list = store.notes("").unwrap();
    assert_eq!(list.iter().map(|n| n.title.as_str()).collect::<Vec<_>>(), ["Ideas", "Plan"]);
    assert_eq!(
        (list[1].preview.as_str(), list[1].levels.as_slice()),
        ("Call Ana 1. Buy milk", &[1u8, 2][..])
    );
    assert_eq!(store.notes("mil").unwrap().len(), 1);
    assert_eq!(
        store.note(&a.id).unwrap().recordings,
        [NoteRecording { transcript: "Call Ana".into(), ..recording }]
    );

    let same = store
        .save_note(&NoteSave {
            id: a.id.clone(),
            title: a.title.clone(),
            doc: a.doc.clone(),
            markdown: a.markdown.clone(),
        })
        .unwrap();
    assert_eq!(same.recordings.len(), 1);

    store.delete_note(&a.id).unwrap();
    assert!(matches!(store.note(&a.id), Err(StoreError::NotFound)));
    store.restore_note(&a.id).unwrap();
    store.delete_note(&a.id).unwrap();
    // The dictation still needs the file, so it stays until that goes as well.
    assert_eq!(store.sweep(&KEEP(), now_ms() + HOUR).unwrap(), Vec::<String>::new());
    assert!(matches!(store.restore_note(&a.id), Err(StoreError::NotFound)));
    store.delete_dictations(&["r".into()]).unwrap();
    assert_eq!(store.sweep(&KEEP(), now_ms() + HOUR).unwrap(), ["r"]);
}

#[test]
fn the_same_word_is_one_entry_and_one_sound_leads_to_one_word() {
    let store = Store::open_in_memory().unwrap();
    let first = store
        .save_word(&Word {
            heard: vec!["pria".into(), "PRIA".into(), "priya".into(), " ".into()],
            ..words::blank("Priya")
        })
        .unwrap();
    assert_eq!(first.heard, ["pria"]);
    store.count_word_uses(std::slice::from_ref(&first.id)).unwrap();
    let again = store.save_word(&Word { heard: vec!["preeya".into()], ..words::blank("priya") }).unwrap();
    assert_eq!((again.id.as_str(), again.uses, again.word.as_str()), (first.id.as_str(), 1, "priya"));
    assert_eq!(again.heard, ["preeya", "pria"]);

    let prius = store.teach_word("pria", "Prius").unwrap();
    assert_eq!(prius.heard, ["pria"]);
    let all = store.words().unwrap();
    assert_eq!(all.iter().find(|w| w.word == "priya").unwrap().heard, ["preeya"]);
    // Editing an entry may remove a variant again.
    let edited = store.save_word(&Word { heard: vec![], ..again }).unwrap();
    assert!(edited.heard.is_empty());
    assert!(matches!(store.save_word(&words::blank("  ")), Err(StoreError::Invalid(_))));
}

#[test]
fn word_lists_from_other_places() {
    let list = |store: &Store| -> Vec<String> {
        store.words().unwrap().iter().map(|w| format!("{}<{}", w.word, w.heard.join("|"))).collect()
    };
    for (csv, words, skipped) in [
        // Wispr Flow: misspelling first.
        (
            "Whisper Flow,Wispr Flow\nKubernetes\n\"pria\",\"Priya\"\n",
            vec!["Kubernetes<", "Priya<pria", "Wispr Flow<Whisper Flow"],
            0,
        ),
        ("\u{feff}Misspelling,Correction\r\nteh,the\r\n", vec!["the<teh"], 0),
        // Talx, with and without its header.
        (
            "word,heard\nkubectl,cube control,cube cuttle\nana\n",
            vec!["ana<", "kubectl<cube control|cube cuttle"],
            0,
        ),
        ("Priya,pria\nIlya,eelya\n", vec!["Ilya<eelya", "Priya<pria"], 0),
        // One word per line, with a double and an empty field.
        ("Soniox\nGroq\ngroq\n\"\"\n,x\n", vec!["Groq<", "Soniox<"], 2),
    ] {
        let store = Store::open_in_memory().unwrap();
        let report = store.import_words(csv).unwrap();
        assert_eq!(list(&store), words, "{csv}");
        assert_eq!((report.added as usize, report.skipped), (words.len(), skipped), "{csv}");

        let copy = Store::open_in_memory().unwrap();
        copy.import_words(&store.export_words().unwrap()).unwrap();
        assert_eq!(list(&copy), list(&store));
    }
}

#[test]
fn snippets_need_something_to_say_and_to_write() {
    let store = Store::open_in_memory().unwrap();
    let new = |say: &str, write: &str| Snippet {
        id: String::new(),
        say: say.into(),
        write: write.into(),
        uses: 0,
        created_at: 0,
    };
    let saved = store.save_snippet(&new(" my  email ", "a@b.co")).unwrap();
    assert_eq!(saved.say, "my email");
    for bad in [new("My email!", "x"), new("...", "x"), new("sign", " ")] {
        assert!(matches!(store.save_snippet(&bad), Err(StoreError::Invalid(_))), "{bad:?}");
    }
    store.count_snippet_uses(&[saved.id.clone(), saved.id.clone()]).unwrap();
    assert_eq!(store.save_snippet(&saved).unwrap().uses, 2);
    store.delete_snippet(&saved.id).unwrap();
    assert!(store.snippets().unwrap().is_empty());
}

#[test]
fn an_export_brings_everything_to_another_computer_once() {
    let store = Store::open_in_memory().unwrap();
    let at = 1_760_000_000_000;
    store.put_dictation(&said("a", at, "um hello there", "Hello there")).unwrap();
    store.put_dictation(&said("gone", at, "five words in this one", "five words in this one")).unwrap();
    store.delete_dictations(&["gone".into()]).unwrap();
    store.create_note("Plan", "{}", "Call Ana").unwrap();
    store.teach_word("pria", "Priya").unwrap();
    store
        .save_style(&Style {
            id: String::new(),
            name: "Family".into(),
            built_in: false,
            ..store.styles().unwrap()[1].clone()
        })
        .unwrap();
    store
        .save_snippet(&Snippet {
            id: String::new(),
            say: "my email".into(),
            write: "a@b.co".into(),
            uses: 0,
            created_at: 0,
        })
        .unwrap();
    let mut settings = store.settings();
    settings.general.typing_wpm = 70;
    store.save_settings(&settings).unwrap();
    write_kv(&store.lock(), "old_key:groq", "gsk_secret").unwrap();

    let file = store.export_all().unwrap();
    assert!(!file.contains("gsk_secret") && !file.contains("five words"));

    let other = Store::open_in_memory().unwrap();
    assert_eq!(other.import_all(&file).unwrap(), ImportReport { added: 5, skipped: 0 });
    assert_eq!(other.import_all(&file).unwrap(), ImportReport { added: 0, skipped: 5 });
    let a = other.dictation("a").unwrap();
    assert!(a.marks == store.dictation("a").unwrap().marks && !a.dictation.has_audio);
    assert_eq!(find(&other, "hello"), ["a"]);
    assert_eq!(other.stats(40).unwrap().total_words, 7);
    assert_eq!(other.settings().general.typing_wpm, 70);
    assert_eq!(other.notes("ana").unwrap().len(), 1);

    let broken = r#"{"talx": 1, "words": [{"word": 4}, 7], "dictations": "none"}"#;
    assert_eq!(other.import_all(broken).unwrap(), ImportReport { added: 0, skipped: 2 });
    for bad in ["", "[]", "{}", "word,heard"] {
        assert!(matches!(other.import_all(bad), Err(StoreError::Invalid(_))), "{bad}");
    }
}
