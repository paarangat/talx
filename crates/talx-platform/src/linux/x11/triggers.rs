//! Single keys and mouse buttons that start a recording, such as the right Ctrl key.
//!
//! The X server reports raw input to everybody who asks. Nothing is held back from the apps, and
//! which letter was pressed never leaves this file.

use super::keys::Keys;
use super::X;
use crate::trigger::{Handle, Raw, Sink, Source, TriggerKey};
use std::collections::HashMap;
use std::sync::Arc;
use x11rb::connection::Connection;
use x11rb::protocol::xinput::{ConnectionExt as _, Device, EventMask, XIEventMask};
use x11rb::protocol::xkb::ConnectionExt as _;
use x11rb::protocol::xproto::{ClientMessageEvent, ConnectionExt as _, EventMask as CoreMask, Keysym};
use x11rb::protocol::Event;

/// The right Alt key is AltGr in most of Europe.
const KEYS: &[(TriggerKey, &[Keysym])] = &[
    (TriggerKey::RightAlt, &[0xffea, 0xfe03]),
    (TriggerKey::RightCtrl, &[0xffe4]),
    (TriggerKey::RightShift, &[0xffe2]),
    (TriggerKey::RightCmd, &[0xffec]),
    (TriggerKey::Fn, &[0x1008_ffd0]),
];

/// Dropping it ends the thread.
struct Listener(Arc<X>);

impl Source for Listener {}

impl Drop for Listener {
    fn drop(&mut self) {
        let x = &self.0;
        // The thread sleeps until something arrives, so we write ourselves a letter.
        let stop = ClientMessageEvent::new(32, x.window, x.atoms.TALX_STOP, [0u32; 5]);
        let _ = x.conn.send_event(false, x.window, CoreMask::NO_EVENT, stop);
        let _ = x.conn.flush();
    }
}

pub fn listen(sink: Sink) -> Option<Handle> {
    let x = Arc::new(X::connect()?);
    if let Err(error) = subscribe(&x) {
        log::warn!("the X server does not report raw input: {error}");
        return None;
    }
    let thread = x.clone();
    std::thread::Builder::new().name("talx-triggers".into()).spawn(move || run(&thread, &sink)).ok()?;
    Some(Box::new(Listener(x)))
}

/// Whether [`listen`] can work here.
pub fn can_listen() -> bool {
    X::connect().is_some_and(|x| subscribe(&x).is_ok())
}

fn subscribe(x: &X) -> anyhow::Result<()> {
    // Since 2.1 raw events also arrive while an app has grabbed the keyboard, a menu for example.
    let version = x.conn.xinput_xi_query_version(2, 1)?.reply()?;
    anyhow::ensure!((version.major_version, version.minor_version) >= (2, 1), "too old");
    x.conn.xkb_use_extension(1, 0)?.reply()?;
    let events = XIEventMask::RAW_KEY_PRESS
        | XIEventMask::RAW_KEY_RELEASE
        | XIEventMask::RAW_BUTTON_PRESS
        | XIEventMask::RAW_BUTTON_RELEASE;
    let mask = EventMask { deviceid: Device::ALL_MASTER.into(), mask: vec![events] };
    x.conn.xinput_xi_select_events(x.root, &[mask])?.check()?;
    Ok(())
}

fn run(x: &X, sink: &Sink) {
    let mut keys = trigger_keys(x);
    loop {
        let raw = match x.conn.wait_for_event() {
            Ok(Event::XinputRawKeyPress(e)) => keys.get(&e.detail).map_or(Raw::Other, |key| Raw::Down(*key)),
            Ok(Event::XinputRawKeyRelease(e)) => match keys.get(&e.detail) {
                Some(key) => Raw::Up(*key),
                None => continue,
            },
            Ok(Event::XinputRawButtonPress(e)) => match button(e.detail) {
                Some(key) => Raw::Down(key),
                None => continue,
            },
            Ok(Event::XinputRawButtonRelease(e)) => match button(e.detail) {
                Some(key) => Raw::Up(key),
                None => continue,
            },
            // The user changed the layout, or plugged in another keyboard.
            Ok(Event::MappingNotify(_)) => {
                keys = trigger_keys(x);
                continue;
            }
            Ok(Event::ClientMessage(e)) if e.type_ == x.atoms.TALX_STOP => return,
            Ok(_) => continue,
            Err(error) => {
                log::warn!("the X server hung up: {error}");
                sink.send(Raw::Lost);
                return;
            }
        };
        sink.send(raw);
    }
}

fn trigger_keys(x: &X) -> HashMap<u32, TriggerKey> {
    let Ok(all) = Keys::read(x) else { return HashMap::new() };
    let codes = |keysyms| all.with_any(keysyms).into_iter().map(u32::from);
    KEYS.iter().flat_map(|(key, keysyms)| codes(keysyms).map(|code| (code, *key))).collect()
}

/// 4 to 7 are the scroll wheel.
fn button(number: u32) -> Option<TriggerKey> {
    match number {
        2 => Some(TriggerKey::Mouse3),
        8 => Some(TriggerKey::Mouse4),
        9 => Some(TriggerKey::Mouse5),
        _ => None,
    }
}
