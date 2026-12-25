//! Global shortcuts. Combinations go through the system's own shortcut service, single keys and
//! mouse buttons through `talx_platform::trigger`. Both end up in one thread that tells the
//! session in the order things happened, so a slow answer never holds up the keyboard.

use crate::{
    app::Talx,
    on_main,
    session::{Action, Session},
};
use std::{
    cell::RefCell,
    collections::HashSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc, OnceLock,
    },
};
use talx_core::{shortcuts::is_single_key, Problem, ProblemKind, ShortcutSettings};
use talx_platform::trigger::{Trigger, Triggers};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// What should be registered. Read again every time, so quick changes in any order end well.
static RECORDING: AtomicBool = AtomicBool::new(false);
static PAUSED: AtomicBool = AtomicBool::new(false);
static KEYS: OnceLock<Sender<Key>> = OnceLock::new();

thread_local! {
    /// What is registered. Only the main thread has it, so nothing can wait for anything here.
    static REGISTERED: RefCell<Registered> = RefCell::default();
}

#[derive(Default)]
struct Registered {
    settings: Option<ShortcutSettings>,
    chords: Vec<(Shortcut, Action)>,
    singles: Vec<(u32, String)>,
    triggers: Option<Triggers>,
}

enum Key {
    Armed(Action),
    Dropped(Action),
    Pressed(Action),
    Released(Action),
}

const ACTIONS: [Action; 5] =
    [Action::Dictate, Action::EditSelection, Action::PasteLast, Action::QuickNote, Action::Cancel];

fn keys_of(settings: &ShortcutSettings, action: Action) -> &str {
    match action {
        Action::Dictate => &settings.dictate,
        Action::EditSelection => &settings.edit_selection,
        Action::PasteLast => &settings.paste_last,
        Action::QuickNote => &settings.quick_note,
        Action::Cancel => &settings.cancel,
    }
}

/// Starts the thread that passes keys on. Once, after `Talx` is managed.
pub fn start(app: &AppHandle) {
    let (tx, rx) = channel();
    if KEYS.set(tx).is_err() {
        return;
    }
    let talx = app.state::<Arc<Talx>>().inner().clone();
    std::thread::Builder::new()
        .name("talx-keys".into())
        .spawn(move || pass_on(&rx, &talx.session))
        .map_or_else(|e| log::error!("shortcuts do not work: {e}"), drop);
}

fn pass_on(keys: &Receiver<Key>, session: &Session) {
    // A held key repeats on some systems, and one that is unregistered while held is let go by us
    // and then again by the person. Only real changes count.
    let mut down = HashSet::new();
    while let Ok(key) = keys.recv() {
        match key {
            Key::Armed(action) => session.armed(action),
            Key::Dropped(action) => session.dropped(action),
            Key::Pressed(action) => {
                if down.insert(action) {
                    session.pressed(action);
                }
            }
            Key::Released(action) => {
                if down.remove(&action) {
                    session.released(action);
                }
            }
        }
    }
}

fn send(key: Key) {
    if let Some(keys) = KEYS.get() {
        let _ = keys.send(key);
    }
}

/// Registers everything in `settings`, and says in plain words what did not work. Safe to call
/// again and again; what has not changed is left alone.
pub fn apply(app: &AppHandle, settings: &ShortcutSettings) -> Vec<Problem> {
    let settings = settings.clone();
    on_main(app, move |app| {
        REGISTERED.with_borrow_mut(|r| {
            r.settings = Some(settings);
            r.update(app)
        })
    })
    .unwrap_or_default()
}

/// While the settings page waits for a new shortcut, the old ones must not fire.
pub fn pause(app: &AppHandle, paused: bool) {
    PAUSED.store(paused, Ordering::SeqCst);
    // Waits: the page listens for keys as soon as this returns.
    on_main(app, |app| REGISTERED.with_borrow_mut(|r| drop(r.update(app))));
}

/// The cancel key belongs to Talx only while it records. At all other times every app has it.
pub fn recording(app: &AppHandle, on: bool) {
    if RECORDING.swap(on, Ordering::SeqCst) != on {
        refresh(app);
    }
}

/// Tries again what did not work before, for example after a permission was given.
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    let job = move || REGISTERED.with_borrow_mut(|r| drop(r.update(&handle)));
    let _ = app.run_on_main_thread(job);
}

/// Whether the system would let Talx have this shortcut. macOS does not tell when another app
/// already uses a combination.
pub fn can_register(app: &AppHandle, keys: &str) -> bool {
    if is_single_key(keys) || !talx_platform::has_global_shortcuts() {
        return true;
    }
    let Ok(chord) = keys.parse::<Shortcut>() else {
        return false;
    };
    on_main(app, move |app| {
        let system = app.global_shortcut();
        // One of our own. Whether that is a clash is for the settings check to say.
        if system.is_registered(chord) {
            return true;
        }
        system.register(chord).and_then(|()| system.unregister(chord)).is_ok()
    })
    .unwrap_or(false)
}

impl Registered {
    /// Makes the system match the settings.
    fn update(&mut self, app: &AppHandle) -> Vec<Problem> {
        let Some(settings) = &self.settings else {
            return Vec::new();
        };
        let mut problems = Vec::new();
        let wanted: Vec<(Action, String)> = if PAUSED.load(Ordering::SeqCst) {
            Vec::new()
        } else {
            let on = |a: &Action| *a != Action::Cancel || RECORDING.load(Ordering::SeqCst);
            let keys = |a| (a, keys_of(settings, a).to_owned());
            ACTIONS.into_iter().filter(on).map(keys).filter(|(_, k)| !k.is_empty()).collect()
        };
        self.update_singles(&wanted, &mut problems);
        // On these desktops only a script or the desktop itself can start Talx, with `talx toggle`.
        // The interface says so; there is nothing to register.
        if talx_platform::has_global_shortcuts() {
            self.update_chords(app, &wanted, &mut problems);
        }
        problems
    }

    fn update_chords(&mut self, app: &AppHandle, wanted: &[(Action, String)], problems: &mut Vec<Problem>) {
        let system = app.global_shortcut();
        let mut chords: Vec<(Shortcut, Action, bool)> = Vec::new();
        for (action, keys) in wanted.iter().filter(|(_, keys)| !is_single_key(keys)) {
            match keys.parse::<Shortcut>() {
                Ok(chord) => chords.push((chord, *action, true)),
                Err(_) => problems.push(taken(&format!("Talx cannot use {}.", spoken(keys)))),
            }
        }
        // Somebody who talks while holding Alt+Space and presses Escape presses Alt+Escape.
        if let Some(cancel) = chords.iter().find(|c| c.1 == Action::Cancel).map(|c| c.0) {
            for (action, keys) in wanted {
                if matches!(action, Action::Dictate | Action::EditSelection) {
                    let held = held_modifiers(keys);
                    if !held.is_empty() {
                        chords.push((
                            Shortcut::new(Some(cancel.mods | held), cancel.key),
                            Action::Cancel,
                            false,
                        ));
                    }
                }
            }
        }

        self.chords.retain(|&(chord, action)| {
            let stays = chords.iter().any(|c| c.0 == chord && c.1 == action);
            if !stays {
                if let Err(e) = system.unregister(chord) {
                    log::warn!("shortcut not given back: {e}");
                }
                send(Key::Released(action));
            }
            stays
        });
        for (chord, action, asked_for) in chords {
            if self.chords.iter().any(|c| c.0 == chord) {
                continue;
            }
            let registered = system.on_shortcut(chord, move |_, _, event| {
                send(match event.state {
                    ShortcutState::Pressed => Key::Pressed(action),
                    ShortcutState::Released => Key::Released(action),
                });
            });
            match registered {
                Ok(()) => self.chords.push((chord, action)),
                Err(e) if asked_for => {
                    log::warn!("shortcut not registered: {e}");
                    let keys = wanted.iter().find(|w| w.0 == action).map(|w| spoken(&w.1));
                    problems.push(taken(&format!("Another app already uses {}.", keys.unwrap_or_default())));
                }
                // Nobody chose this one; plain Escape still works after letting go.
                Err(_) => {}
            }
        }
    }

    fn update_singles(&mut self, wanted: &[(Action, String)], problems: &mut Vec<Problem>) {
        let singles: Vec<(u32, String)> = wanted
            .iter()
            .filter(|(_, keys)| is_single_key(keys))
            .map(|(action, keys)| (*action as u32, keys.clone()))
            .collect();
        if self.triggers.is_none() && !singles.is_empty() {
            self.triggers = Triggers::start(|trigger| {
                let action = |id: u32| ACTIONS.into_iter().find(|a| *a as u32 == id);
                let key = match trigger {
                    Trigger::Armed { id } => action(id).map(Key::Armed),
                    Trigger::Down { id } => action(id).map(Key::Pressed),
                    Trigger::Up { id } => action(id).map(Key::Released),
                    Trigger::Dropped { id } => action(id).map(Key::Dropped),
                };
                if let Some(key) = key {
                    send(key);
                }
            });
            self.singles.clear();
        }
        match &self.triggers {
            Some(triggers) if self.singles != singles => {
                triggers.set(&singles);
                self.singles = singles;
            }
            None if !singles.is_empty() => {
                let message = "Talx may not notice single keys yet. Allow it in the system settings, or choose a combination of keys.";
                problems.push(Problem { kind: ProblemKind::Unknown, message: message.into(), action: None });
            }
            _ => {}
        }
    }
}

fn taken(what: &str) -> Problem {
    let message = format!("{what} Choose a different shortcut.");
    Problem { kind: ProblemKind::Unknown, message, action: None }
}

/// The modifiers that are down while this shortcut is held.
fn held_modifiers(keys: &str) -> Modifiers {
    match keys {
        "RightAlt" => Modifiers::ALT,
        "RightCmd" => Modifiers::SUPER,
        "RightCtrl" => Modifiers::CONTROL,
        "RightShift" => Modifiers::SHIFT,
        _ => keys.parse::<Shortcut>().map(|s| s.mods).unwrap_or_default(),
    }
}

/// "Ctrl+Shift+Space" the way people write it.
fn spoken(keys: &str) -> String {
    let name = |key: &str| match key {
        "Alt" if cfg!(target_os = "macos") => "Option".to_owned(),
        "Cmd" => "Command".to_owned(),
        "Ctrl" if cfg!(target_os = "macos") => "Control".to_owned(),
        _ => key.to_owned(),
    };
    keys.split('+').map(name).collect::<Vec<_>>().join(" + ")
}
