//! Talx and a stand-in app on a real X server. Run them with
//! `xvfb-run -a cargo test -p talx-platform -- --ignored`.

use super::keys::Keys;
use super::*;
use crate::trigger::{Trigger, Triggers};
use crate::{Insert, Inserted};
use parking_lot::{Mutex, MutexGuard};
use std::sync::mpsc::{channel, Receiver, Sender};
use talx_core::PasteMethod;
use x11rb::protocol::xkb::ConnectionExt as _;
use x11rb::protocol::xproto::{InputFocus, KeyButMask, KeyPressEvent, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
use x11rb::protocol::xtest::ConnectionExt as _;

const LONG: Duration = Duration::from_secs(10);

/// There is one screen, one keyboard and one clipboard, so the tests take turns. A connection
/// stays open between them, because an X server starts again when the last app is gone.
fn alone() -> MutexGuard<'static, Option<X>> {
    static SCREEN: Mutex<Option<X>> = Mutex::new(None);
    let mut screen = SCREEN.lock();
    screen.get_or_insert_with(|| X::connect().expect("an X server"));
    screen
}

/// What reached the app.
#[derive(Debug, PartialEq)]
enum Got {
    Pasted(String),
    Undo,
    Letter(char),
}

/// An app with one window that has the keyboard. It lives until its [`Receiver`] is dropped.
fn open_app(class: &'static str) -> Receiver<Got> {
    let (got, gets) = channel();
    let (ready, is_ready) = channel();
    std::thread::spawn(move || {
        let x = X::connect().expect("an X server");
        show_window(&x, class);
        ready.send(()).unwrap();
        while let Some(press) = x.wait_for(LONG, key_press) {
            if react(&x, &press, &got).is_none() {
                return;
            }
        }
    });
    is_ready.recv_timeout(LONG).unwrap();
    gets
}

fn show_window(x: &X, class: &str) {
    let window = x.conn.generate_id().unwrap();
    let events = CreateWindowAux::new().event_mask(EventMask::KEY_PRESS);
    let kind = WindowClass::INPUT_OUTPUT;
    let names = format!("{class}\0{class}\0");
    x.conn.create_window(0, window, x.root, 0, 0, 200, 100, 0, kind, 0, &events).unwrap().check().unwrap();
    let property = (AtomEnum::WM_CLASS, AtomEnum::STRING);
    x.conn.change_property8(PropMode::REPLACE, window, property.0, property.1, names.as_bytes()).unwrap();
    x.conn.map_window(window).unwrap();
    x.conn.set_input_focus(InputFocus::PARENT, window, x11rb::CURRENT_TIME).unwrap().check().unwrap();
    x.conn.sync().unwrap();
}

fn key_press(event: Event) -> Option<KeyPressEvent> {
    match event {
        Event::KeyPress(press) => Some(press),
        _ => None,
    }
}

/// Does what apps do with a key. `None` once nobody wants to hear about it.
fn react(x: &X, press: &KeyPressEvent, got: &Sender<Got>) -> Option<()> {
    let held = |key: KeyButMask| u16::from(press.state) & u16::from(key) != 0;
    // Looked up at this very moment, as apps do: a letter lent to a free key may be gone soon.
    let printed = x.conn.get_keyboard_mapping(press.detail, 1).ok()?.reply().ok()?.keysyms;
    let sym = printed[usize::from(held(KeyButMask::SHIFT))];
    let ctrl = held(KeyButMask::CONTROL);
    let got_this = match printed[0] {
        0x76 if ctrl => Got::Pasted(clipboard::read_text(x, x.atoms.CLIPBOARD)?),
        0xff63 if held(KeyButMask::SHIFT) => Got::Pasted(clipboard::read_text(x, AtomEnum::PRIMARY.into())?),
        0x7a if ctrl => Got::Undo,
        // Shift, Ctrl and the like.
        0xffe1..=0xffee => return Some(()),
        _ => Got::Letter(char::from_u32(sym & 0x00ff_ffff)?),
    };
    got.send(got_this).ok()
}

fn request(text: &str, method: PasteMethod) -> Insert {
    Insert { text: text.into(), method, restore_clipboard: true, press_enter: false }
}

#[test]
#[ignore = "needs an X server"]
fn an_app_gets_the_text_and_the_clipboard_comes_back() {
    let _alone = alone();
    let app = open_app("Editor");
    assert!(copy("copied earlier"));
    // The second one is so long that it travels in pieces.
    for text in ["Grüße, Sam. 🚀".to_string(), "word ".repeat(120_000)] {
        assert_eq!(insert(&request(&text, PasteMethod::Paste)), Inserted::Pasted);
        assert!(app.recv_timeout(LONG).unwrap() == Got::Pasted(text));
        assert_eq!(clipboard_text().as_deref(), Some("copied earlier"));
    }
    assert!(undo_insert());
    assert_eq!(app.recv_timeout(LONG).unwrap(), Got::Undo);
    // Once is enough: a second one would undo the user's own work.
    assert!(!undo_insert());
}

#[test]
#[ignore = "needs an X server"]
fn an_old_terminal_gets_the_text_its_own_way() {
    let _alone = alone();
    let terminal = open_app("XTerm");
    assert!(copy("copied earlier"));
    assert_eq!(insert(&request("ls", PasteMethod::Paste)), Inserted::Pasted);
    assert_eq!(terminal.recv_timeout(LONG).unwrap(), Got::Pasted("ls".into()));
    assert_eq!(clipboard_text().as_deref(), Some("copied earlier"));
}

#[test]
#[ignore = "needs an X server"]
fn letters_arrive_that_the_keyboard_does_not_have() {
    let _alone = alone();
    let app = open_app("Editor");
    let text = "Ab, привет नम";
    assert_eq!(insert(&request(text, PasteMethod::Type)), Inserted::Typed);
    let typed: String = text
        .chars()
        .map(|_| match app.recv_timeout(LONG).unwrap() {
            Got::Letter(letter) => letter,
            other => panic!("{other:?} instead of a letter"),
        })
        .collect();
    assert_eq!(typed, text);
}

#[test]
#[ignore = "needs an X server"]
fn undo_leaves_another_app_alone() {
    let _alone = alone();
    let first = open_app("Editor");
    assert_eq!(insert(&request("Hello.", PasteMethod::Paste)), Inserted::Pasted);
    assert_eq!(first.recv_timeout(LONG).unwrap(), Got::Pasted("Hello.".into()));
    let second = open_app("Browser");
    assert_eq!(frontmost_app().unwrap().id, "browser");
    assert!(!undo_insert());
    assert!(second.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
#[ignore = "needs an X server"]
fn a_single_key_starts_and_stops() {
    let _alone = alone();
    let (heard, hears) = channel();
    let sink = move |trigger| heard.send(trigger).unwrap();
    let triggers = Triggers::start(sink).expect("DISPLAY is set, and WAYLAND_DISPLAY is not");
    triggers.set(&[(7, "RightCtrl".into())]);
    let x = X::connect().unwrap();
    x.conn.xkb_use_extension(1, 0).unwrap().reply().unwrap();
    let key = Keys::read(&x).unwrap().with_any(&[0xffe4])[0];
    let send = |kind| {
        x.conn.xtest_fake_input(kind, key, 0, x11rb::NONE, 0, 0, 0).unwrap();
        x.conn.sync().unwrap();
    };
    send(KEY_PRESS_EVENT);
    assert_eq!(hears.recv_timeout(LONG).unwrap(), Trigger::Armed { id: 7 });
    assert_eq!(hears.recv_timeout(LONG).unwrap(), Trigger::Down { id: 7 });
    send(KEY_RELEASE_EVENT);
    assert_eq!(hears.recv_timeout(LONG).unwrap(), Trigger::Up { id: 7 });
}
