//! X11, where every program may look at the others, press keys and answer for the clipboard.

mod clipboard;
mod insert;
mod keys;
mod selection;
#[cfg(test)]
mod tests;
mod triggers;
mod windows;

pub use insert::{insert, undo_insert};
pub use selection::selected_text;
pub use triggers::{can_listen, listen};
pub use windows::{frontmost_app, running_apps};

use clipboard::{Content, Owner};
use std::time::{Duration, Instant};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::errors::ReplyOrIdError;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, PropMode, Timestamp, Window, WindowClass,
};
use x11rb::protocol::{xtest, Event};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        CLIPBOARD,
        TARGETS,
        MULTIPLE,
        TIMESTAMP,
        ATOM_PAIR,
        INCR,
        UTF8_STRING,
        TEXT,
        PLAIN_UTF8: b"text/plain;charset=utf-8",
        PLAIN: b"text/plain",
        PASSWORD_HINT: b"x-kde-passwordManagerHint",
        TALX_VALUE,
        TALX_TIME,
        TALX_STOP,
        _NET_SUPPORTED,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WM_WINDOW_TYPE_DESKTOP,
    }
}

/// One connection to the X server, with a window nobody sees to send and receive with. Opening one
/// takes about a millisecond, so every operation has its own and none waits for another.
struct X {
    conn: RustConnection,
    root: Window,
    window: Window,
    atoms: Atoms,
}

impl X {
    fn connect() -> Option<Self> {
        match Self::try_connect() {
            Ok(x) => Some(x),
            Err(error) => {
                log::warn!("no connection to the X server: {error}");
                None
            }
        }
    }

    fn try_connect() -> anyhow::Result<Self> {
        let (conn, screen) = x11rb::connect(None)?;
        let root = conn.setup().roots[screen].root;
        let atoms = Atoms::new(&conn)?.reply()?;
        let window = Self::hidden_window(&conn, root)?;
        Ok(Self { conn, root, window, atoms })
    }

    fn hidden_window(conn: &RustConnection, root: Window) -> Result<Window, ReplyOrIdError> {
        let window = conn.generate_id()?;
        let events = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        conn.create_window(0, window, root, -1, -1, 1, 1, 0, WindowClass::INPUT_ONLY, 0, &events)?.check()?;
        Ok(window)
    }

    /// The first event `pick` takes. Others that arrive meanwhile are dropped.
    fn wait_for<T>(&self, timeout: Duration, mut pick: impl FnMut(Event) -> Option<T>) -> Option<T> {
        let deadline = Instant::now() + timeout;
        self.conn.flush().ok()?;
        loop {
            match self.conn.poll_for_event().ok()? {
                Some(event) => {
                    if let Some(found) = pick(event) {
                        return Some(found);
                    }
                }
                None if Instant::now() >= deadline => return None,
                None => std::thread::sleep(Duration::from_micros(500)),
            }
        }
    }

    /// The clock of the X server. Claims on the clipboard are compared by it.
    fn now(&self) -> Timestamp {
        let touch = self.conn.change_property8(
            PropMode::REPLACE,
            self.window,
            self.atoms.TALX_TIME,
            AtomEnum::STRING,
            b"",
        );
        if touch.is_err() {
            return x11rb::CURRENT_TIME;
        }
        self.wait_for(Duration::from_millis(500), |event| match event {
            Event::PropertyNotify(e) if e.atom == self.atoms.TALX_TIME => Some(e.time),
            _ => None,
        })
        .unwrap_or(x11rb::CURRENT_TIME)
    }

    /// Which program a window belongs to. All windows of one program share these bits, also the
    /// hidden ones that toolkits use for the clipboard.
    fn client_of(&self, window: Window) -> u32 {
        window & !self.conn.setup().resource_id_mask
    }
}

/// Whether we may press keys for the user. Nearly every X server allows it.
pub fn can_type() -> bool {
    X::connect()
        .is_some_and(|x| x.conn.extension_information(xtest::X11_EXTENSION_NAME).ok().flatten().is_some())
}

pub fn copy(text: &str) -> bool {
    let copied = (|| {
        let x = X::connect()?;
        Owner::get()?.offer(&x, x.atoms.CLIPBOARD, Content::text(&x, text), None).then_some(())
    })();
    copied.is_some()
}

pub fn clipboard_text() -> Option<String> {
    let x = X::connect()?;
    clipboard::read_text(&x, x.atoms.CLIPBOARD)
}
