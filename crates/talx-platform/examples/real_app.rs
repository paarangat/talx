//! Writes into the text editor that comes with macOS or Windows, and looks at what arrived:
//! `cargo run -p talx-platform --example real_app`. It uses the keyboard and the clipboard for a
//! few seconds, so leave both alone meanwhile. For Linux there is `src/linux/x11/tests.rs`.
//!
//! The checks on every pull request run it, because only a real app shows whether pasting works.

#[cfg(target_os = "macos")]
#[path = "real_app/macos.rs"]
mod system;
#[cfg(windows)]
#[path = "real_app/windows.rs"]
mod system;

#[cfg(target_os = "linux")]
fn main() {
    eprintln!("On Linux, run: xvfb-run -a cargo test -p talx-platform -- --ignored");
}

#[cfg(not(target_os = "linux"))]
fn main() -> std::process::ExitCode {
    check::main()
}

#[cfg(not(target_os = "linux"))]
mod check {
    use super::system;
    use std::process::{Command, ExitCode};
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};
    use talx_core::PasteMethod;
    use talx_platform::trigger::{Trigger, Triggers};
    use talx_platform::*;

    type Outcome = Result<(), String>;

    const EARLIER: &str = "copied earlier";

    pub fn main() -> ExitCode {
        // Talx does not listen to its own keys, so the person at the keyboard is another process.
        if let Some(keys) = std::env::args().nth(1) {
            system::press(&keys);
            return ExitCode::SUCCESS;
        }
        let (jobs, todo) = channel();
        set_main_thread(move |job| drop(jobs.send(job)));
        let checks = std::thread::spawn(run);
        while !checks.is_finished() {
            todo.try_iter().for_each(|job| job());
            system::serve(Duration::from_millis(5));
        }
        if checks.join().unwrap_or(false) {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }

    fn run() -> bool {
        println!("{}, {:?}", system_name(), permissions());
        let editor = match open_editor() {
            Ok(editor) => editor,
            Err(why) => {
                println!("FAILED an editor opens: {why}");
                return false;
            }
        };
        let long = "All of this has to arrive. ".repeat(8_000);
        let checks: &[(&str, &dyn Fn() -> Outcome)] = &[
            ("a text is pasted, and the clipboard comes back", &|| {
                writes("Grüße, Sam. 🚀", PasteMethod::Paste, Inserted::Pasted)
            }),
            ("a long text arrives whole", &|| writes(&long, PasteMethod::Paste, Inserted::Pasted)),
            ("a text is typed", &|| writes("Typed, नमस्ते, привет.", PasteMethod::Type, Inserted::Typed)),
            ("the last text is taken back, once", &takes_back),
            ("one held key starts and stops", &one_key),
        ];
        let mut good = true;
        for (what, check) in checks {
            match check() {
                Ok(()) => println!("ok     {what}"),
                Err(why) => {
                    good = false;
                    println!("FAILED {what}: {why}");
                }
            }
        }
        system::close(editor);
        good
    }

    fn open_editor() -> Result<system::Editor, String> {
        let file = std::env::temp_dir().join("talx.txt");
        std::fs::write(&file, "").map_err(|e| e.to_string())?;
        let editor = system::open(&file).map_err(|e| e.to_string())?;
        until(|| frontmost_app().is_some_and(|app| app.id.eq_ignore_ascii_case(system::EDITOR)))
            .map_err(|()| format!("{:?} is in front", frontmost_app()))?;
        // The window is there a moment before the text field in it has the keyboard.
        std::thread::sleep(Duration::from_secs(2));
        Ok(editor)
    }

    fn until(done: impl Fn() -> bool) -> Result<(), ()> {
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_secs(30) {
            if done() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(())
    }

    fn request(text: &str, method: PasteMethod) -> Insert {
        Insert { text: text.into(), method, restore_clipboard: true, press_enter: false }
    }

    /// Presses keys the way a person does, from outside of Talx.
    fn press(keys: &str) -> Outcome {
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        Command::new(me).arg(keys).status().map(drop).map_err(|e| e.to_string())
    }

    /// Replaces everything in the editor with `text`, and reads it back the way "change the
    /// selected text" does.
    fn writes(text: &str, method: PasteMethod, expected: Inserted) -> Outcome {
        copy(EARLIER);
        press("select-all")?;
        let inserted = insert(&request(text, method));
        same("the answer", &inserted, &expected)?;
        holds(text)
    }

    fn holds(text: &str) -> Outcome {
        same("the clipboard after writing", &clipboard_text().as_deref(), &Some(EARLIER))?;
        press("select-all")?;
        // Editors lay out a long text before they answer, and the Macs of GitHub are slow at it. A
        // copy that comes after nobody waits for it any more would spoil the next check too.
        std::thread::sleep(Duration::from_millis(300 + text.len() as u64 / 40));
        let there = selected_text().unwrap_or_default().replace("\r\n", "\n");
        same("the text in the editor", &there.trim_end_matches('\n'), &text)?;
        same("the clipboard after reading", &clipboard_text().as_deref(), &Some(EARLIER))
    }

    fn takes_back() -> Outcome {
        writes("First.", PasteMethod::Paste, Inserted::Pasted)?;
        same("the answer", &insert(&request("Second.", PasteMethod::Paste)), &Inserted::Pasted)?;
        same("taking it back", &undo_insert(), &true)?;
        std::thread::sleep(Duration::from_millis(500));
        holds("First.")?;
        same("taking it back again", &undo_insert(), &false)
    }

    fn one_key() -> Outcome {
        let (heard, hears) = channel();
        let sink = move |trigger| drop(heard.send(trigger));
        let triggers = Triggers::start(sink).ok_or("the system does not let Talx listen")?;
        triggers.set(&[(7, "RightCtrl".into())]);
        std::thread::sleep(Duration::from_millis(500));
        press("hold-right-ctrl")?;
        for expected in [Trigger::Armed { id: 7 }, Trigger::Down { id: 7 }, Trigger::Up { id: 7 }] {
            let next = hears.recv_timeout(Duration::from_secs(5)).map_err(|_| format!("no {expected:?}"))?;
            same("the trigger", &next, &expected)?;
        }
        Ok(())
    }

    fn same<T: PartialEq + std::fmt::Debug>(what: &str, is: &T, should_be: &T) -> Outcome {
        if is == should_be {
            return Ok(());
        }
        let short = |value| {
            let all = format!("{value:?}");
            let start: String = all.chars().take(120).collect();
            format!("{start} ({} long)", all.len())
        };
        Err(format!("{what} is {} and should be {}", short(is), short(should_be)))
    }
}
