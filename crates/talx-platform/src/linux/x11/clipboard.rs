//! The clipboard of X11 is not a place but a promise: whoever copied last answers when somebody
//! pastes. That is a gift for us. We see exactly when an app collects the text, and which one.
//!
//! [`Owner`] is the side that answers, on a thread that lives as long as Talx. The functions below
//! it are the side that asks.

use super::X;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, EventMask, PropMode, Property,
    PropertyNotifyEvent, SelectionNotifyEvent, SelectionRequestEvent, Timestamp, Window,
    SELECTION_NOTIFY_EVENT,
};
use x11rb::protocol::Event;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::NONE;

/// More than this travels in pieces. X servers accept bigger ones, but every other program waits
/// while they are copied.
const PIECE: usize = 200_000;

/// An app that asked for something and stopped collecting it.
const ABANDONED: Duration = Duration::from_secs(20);

/// How long the owner of the clipboard may take for one answer.
const ANSWER: Duration = Duration::from_secs(1);

/// How long saving the old clipboard may take altogether. The user is waiting for the paste.
const SNAPSHOT: Duration = Duration::from_millis(1500);

/// Something in one of the forms an app may ask for.
#[derive(Clone, Debug, PartialEq)]
struct Form {
    target: Atom,
    kind: Atom,
    bytes: Arc<Vec<u8>>,
}

/// One thing on the clipboard, in all its forms.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Content(Vec<Form>);

impl Content {
    pub fn text(x: &X, text: &str) -> Self {
        let bytes = Arc::new(text.as_bytes().to_vec());
        let a = &x.atoms;
        let mut forms: Vec<Form> = [a.UTF8_STRING, a.PLAIN_UTF8, a.PLAIN]
            .map(|target| Form { target, kind: target, bytes: bytes.clone() })
            .into();
        // "Whatever text you have": the answer says which kind it is.
        forms.push(Form { target: a.TEXT, kind: a.UTF8_STRING, bytes });
        // The oldest form knows only Latin letters. Half a text would be worse than none.
        if let Some(latin) =
            text.chars().map(|c| u8::try_from(u32::from(c)).ok()).collect::<Option<Vec<u8>>>()
        {
            let string = Atom::from(AtomEnum::STRING);
            forms.push(Form { target: string, kind: string, bytes: Arc::new(latin) });
        }
        Self(forms)
    }

    /// Asks clipboard managers not to keep it. It is only there for a moment.
    pub fn passing(mut self, x: &X) -> Self {
        let hint = x.atoms.PASSWORD_HINT;
        self.0.push(Form { target: hint, kind: hint, bytes: Arc::new(b"secret".to_vec()) });
        self
    }

    fn form(&self, target: Atom) -> Option<&Form> {
        self.0.iter().find(|form| form.target == target)
    }
}

/// What happened to something we offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report {
    /// An app is reading the text.
    Read { window: Window, at: Instant },
    /// Somebody else copied something.
    Replaced,
}

struct Offer {
    content: Content,
    since: Timestamp,
    reports: Option<Sender<Report>>,
}

impl Offer {
    fn report(&self, report: Report) {
        if let Some(reports) = &self.reports {
            // Nobody listens any more once a paste is settled.
            let _ = reports.send(report);
        }
    }
}

/// A long answer that is being collected in pieces.
struct Delivery {
    window: Window,
    property: Atom,
    form: Form,
    sent: usize,
    last_step: Instant,
    reports: Option<Sender<Report>>,
}

pub struct Owner {
    x: X,
    offers: Mutex<HashMap<Atom, Offer>>,
}

static OWNER: Mutex<Option<Arc<Owner>>> = Mutex::new(None);

impl Owner {
    /// Starts the answering thread on first use, and again if the X server hung up on it.
    pub fn get() -> Option<Arc<Self>> {
        let mut owner = OWNER.lock();
        if owner.is_none() {
            let new = Arc::new(Self { x: X::connect()?, offers: Mutex::default() });
            let answering = new.clone();
            std::thread::Builder::new()
                .name("talx-clipboard".into())
                .spawn(move || {
                    answering.answer();
                    *OWNER.lock() = None;
                })
                .ok()?;
            *owner = Some(new);
        }
        owner.clone()
    }

    /// Puts `content` on the clipboard, or on the selection of the mouse. `x` is a connection of
    /// the caller: the events of our own belong to the thread.
    pub fn offer(&self, x: &X, selection: Atom, content: Content, reports: Option<Sender<Report>>) -> bool {
        let since = x.now();
        self.offers.lock().insert(selection, Offer { content, since, reports });
        // Must come from the connection that answers.
        let claimed = self.x.conn.set_selection_owner(self.x.window, selection, since).is_ok()
            && self.x.conn.sync().is_ok()
            && self.owns(selection);
        if !claimed {
            log::warn!("the X server did not give us the clipboard");
            self.offers.lock().remove(&selection);
        }
        claimed
    }

    /// Puts back what [`snapshot`] found.
    pub fn restore(&self, x: &X, selection: Atom, content: Content) {
        if content.0.is_empty() {
            let since =
                self.offers.lock().remove(&selection).map_or(x11rb::CURRENT_TIME, |offer| offer.since);
            let _ = self.x.conn.set_selection_owner(NONE, selection, since);
            let _ = self.x.conn.flush();
        } else {
            self.offer(x, selection, content, None);
        }
    }

    pub fn owns(&self, selection: Atom) -> bool {
        owner(&self.x, selection) == Some(self.x.window)
    }

    fn answer(&self) {
        let mut deliveries: Vec<Delivery> = Vec::new();
        loop {
            let result = match self.x.conn.wait_for_event() {
                Ok(Event::SelectionRequest(request)) => self.serve(request, &mut deliveries),
                Ok(Event::PropertyNotify(event)) if event.state == Property::DELETE => {
                    self.deliver(event, &mut deliveries)
                }
                Ok(Event::SelectionClear(event)) => {
                    let mut offers = self.offers.lock();
                    // A late notice, about something we have copied over ourselves, is no news.
                    if !self.owns(event.selection) {
                        if let Some(offer) = offers.remove(&event.selection) {
                            offer.report(Report::Replaced);
                        }
                    }
                    Ok(())
                }
                Ok(_) => Ok(()),
                Err(error) => {
                    log::warn!("the X server hung up: {error}");
                    return;
                }
            };
            if let Err(error) = result {
                // Usually an app that closed while it was pasting.
                log::debug!("a clipboard answer was not delivered: {error}");
            }
            deliveries.retain(|delivery| delivery.last_step.elapsed() < ABANDONED);
        }
    }

    fn serve(&self, request: SelectionRequestEvent, deliveries: &mut Vec<Delivery>) -> anyhow::Result<()> {
        let x = &self.x;
        // Very old programs leave the property empty and expect the answer under the target's name.
        let property = if request.property == NONE { request.target } else { request.property };
        let answered = {
            let offers = self.offers.lock();
            match offers.get(&request.selection) {
                Some(offer) if request.target == x.atoms.MULTIPLE => {
                    self.put_several(offer, request.requestor, property, deliveries)?
                }
                Some(offer) => self.put(offer, request.requestor, property, request.target, deliveries)?,
                None => false,
            }
        };
        let notice = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property: if answered { property } else { NONE },
        };
        x.conn.send_event(false, request.requestor, EventMask::NO_EVENT, notice)?;
        x.conn.flush()?;
        Ok(())
    }

    /// Several forms in one go. Those we do not have are crossed out in the list.
    fn put_several(
        &self,
        offer: &Offer,
        window: Window,
        property: Atom,
        deliveries: &mut Vec<Delivery>,
    ) -> anyhow::Result<bool> {
        let x = &self.x;
        let list = x.conn.get_property(false, window, property, x.atoms.ATOM_PAIR, 0, 1024)?.reply()?;
        let Some(atoms) = list.value32() else { return Ok(false) };
        let mut atoms: Vec<Atom> = atoms.collect();
        for pair in atoms.chunks_exact_mut(2) {
            if !self.put(offer, window, pair[1], pair[0], deliveries)? {
                pair[1] = NONE;
            }
        }
        x.conn.change_property32(PropMode::REPLACE, window, property, x.atoms.ATOM_PAIR, &atoms)?;
        Ok(true)
    }

    /// Puts one form where the app wants it. `false` if we do not have it.
    fn put(
        &self,
        offer: &Offer,
        window: Window,
        property: Atom,
        target: Atom,
        deliveries: &mut Vec<Delivery>,
    ) -> anyhow::Result<bool> {
        let x = &self.x;
        if target == x.atoms.TARGETS {
            let ours = [x.atoms.TARGETS, x.atoms.MULTIPLE, x.atoms.TIMESTAMP];
            let targets: Vec<Atom> =
                ours.into_iter().chain(offer.content.0.iter().map(|f| f.target)).collect();
            x.conn.change_property32(PropMode::REPLACE, window, property, AtomEnum::ATOM, &targets)?;
            return Ok(true);
        }
        if target == x.atoms.TIMESTAMP {
            x.conn.change_property32(
                PropMode::REPLACE,
                window,
                property,
                AtomEnum::INTEGER,
                &[offer.since],
            )?;
            return Ok(true);
        }
        let Some(form) = offer.content.form(target) else { return Ok(false) };
        if target != x.atoms.PASSWORD_HINT {
            offer.report(Report::Read { window, at: Instant::now() });
        }
        if form.bytes.len() <= PIECE.min(x.conn.maximum_request_bytes() / 2) {
            x.conn.change_property8(PropMode::REPLACE, window, property, form.kind, &form.bytes)?;
            return Ok(true);
        }
        // The app takes a piece by deleting the property, and that is what we listen for.
        let listen = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
        x.conn.change_window_attributes(window, &listen)?;
        let size = u32::try_from(form.bytes.len()).unwrap_or(u32::MAX);
        x.conn.change_property32(PropMode::REPLACE, window, property, x.atoms.INCR, &[size])?;
        deliveries.retain(|d| (d.window, d.property) != (window, property));
        deliveries.push(Delivery {
            window,
            property,
            form: form.clone(),
            sent: 0,
            last_step: Instant::now(),
            reports: offer.reports.clone(),
        });
        Ok(true)
    }

    /// The next piece of a long answer, and an empty one at the end.
    fn deliver(&self, event: PropertyNotifyEvent, deliveries: &mut Vec<Delivery>) -> anyhow::Result<()> {
        let x = &self.x;
        let Some(at) = deliveries.iter().position(|d| (d.window, d.property) == (event.window, event.atom))
        else {
            return Ok(());
        };
        let delivery = &mut deliveries[at];
        let bytes = &delivery.form.bytes;
        let end = bytes.len().min(delivery.sent + PIECE.min(x.conn.maximum_request_bytes() / 2));
        let piece = &bytes[delivery.sent..end];
        x.conn.change_property8(
            PropMode::REPLACE,
            delivery.window,
            delivery.property,
            delivery.form.kind,
            piece,
        )?;
        let done = piece.is_empty();
        delivery.sent = end;
        delivery.last_step = Instant::now();
        if let Some(reports) = &delivery.reports {
            let _ = reports.send(Report::Read { window: delivery.window, at: delivery.last_step });
        }
        if done {
            let quiet = ChangeWindowAttributesAux::new().event_mask(EventMask::NO_EVENT);
            x.conn.change_window_attributes(delivery.window, &quiet)?;
            deliveries.remove(at);
        }
        x.conn.flush()?;
        Ok(())
    }
}

/// The window that answers for a selection.
pub fn owner(x: &X, selection: Atom) -> Option<Window> {
    let owner = x.conn.get_selection_owner(selection).ok()?.reply().ok()?.owner;
    (owner != NONE).then_some(owner)
}

pub fn read_text(x: &X, selection: Atom) -> Option<String> {
    owner(x, selection)?;
    let offered = offered(x, selection);
    // Some programs answer without having a list of what they offer.
    let has = |target| offered.is_empty() || offered.contains(&target);
    for target in [x.atoms.UTF8_STRING, x.atoms.PLAIN_UTF8] {
        if let Some(form) = has(target).then(|| read(x, selection, target, ANSWER)).flatten() {
            return String::from_utf8(Arc::unwrap_or_clone(form.bytes)).ok();
        }
    }
    let string = Atom::from(AtomEnum::STRING);
    let form = has(string).then(|| read(x, selection, string, ANSWER)).flatten()?;
    Some(form.bytes.iter().map(|byte| char::from(*byte)).collect())
}

/// Everything worth keeping of what is on the clipboard, so that it can be put back.
pub fn snapshot(x: &X, selection: Atom) -> Content {
    let deadline = Instant::now() + SNAPSHOT;
    if owner(x, selection).is_none() {
        return Content::default();
    }
    let names = offered(x, selection).into_iter().filter_map(|atom| {
        let name = x.conn.get_atom_name(atom).ok()?.reply().ok()?.name;
        Some((atom, String::from_utf8(name).ok()?))
    });
    let mut forms = Vec::new();
    for target in worth_keeping(&names.collect::<Vec<_>>()) {
        let left = deadline.saturating_duration_since(Instant::now()).min(ANSWER);
        if left.is_zero() {
            log::warn!("saving the clipboard took too long, a part of it is lost");
            break;
        }
        forms.extend(read(x, selection, target, left));
    }
    Content(forms)
}

/// Apps offer up to thirty forms of the same thing and make each one when asked. These are the
/// ones other apps ask for; of a picture, one form is enough.
fn worth_keeping(offered: &[(Atom, String)]) -> Vec<Atom> {
    const FORMS: &[&str] = &[
        "UTF8_STRING",
        "text/plain;charset=utf-8",
        "text/plain",
        "STRING",
        "TEXT",
        "text/html",
        "text/rtf",
        "application/rtf",
        "text/uri-list",
        "x-special/gnome-copied-files",
        "application/x-kde-cutselection",
        "x-kde-passwordManagerHint",
        "chromium/x-web-custom-data",
    ];
    const PICTURES: &[&str] =
        &["image/png", "image/tiff", "image/bmp", "image/jpeg", "image/webp", "image/gif", "image/svg+xml"];
    let find = |name: &&str| offered.iter().find(|(_, offered)| offered == name).map(|(atom, _)| *atom);
    let mut keep: Vec<Atom> = FORMS.iter().filter_map(|name| find(&name)).collect();
    keep.extend(PICTURES.iter().find_map(|name| find(&name)));
    keep
}

fn offered(x: &X, selection: Atom) -> Vec<Atom> {
    let Some(list) = read(x, selection, x.atoms.TARGETS, ANSWER) else { return Vec::new() };
    list.bytes.chunks_exact(4).map(|b| Atom::from_ne_bytes([b[0], b[1], b[2], b[3]])).collect()
}

/// Asks the owner for one form.
fn read(x: &X, selection: Atom, target: Atom, timeout: Duration) -> Option<Form> {
    let property = x.atoms.TALX_VALUE;
    let request = |time| x.conn.convert_selection(x.window, selection, target, property, time);
    request(x11rb::CURRENT_TIME).ok()?;
    let answered = x.wait_for(timeout, |event| match event {
        Event::SelectionNotify(e) if (e.selection, e.target) == (selection, target) => {
            Some(e.property != NONE)
        }
        _ => None,
    })?;
    if !answered {
        return None;
    }
    // Deleting the property tells the owner that we have it.
    let take =
        || x.conn.get_property(true, x.window, property, AtomEnum::ANY, 0, u32::MAX / 4).ok()?.reply().ok();
    let first = take()?;
    if first.type_ != x.atoms.INCR {
        return Some(Form { target, kind: first.type_, bytes: Arc::new(first.value) });
    }
    let mut bytes = Vec::new();
    loop {
        x.wait_for(timeout, |event| match event {
            Event::PropertyNotify(e) if e.atom == property && e.state == Property::NEW_VALUE => Some(()),
            _ => None,
        })?;
        let piece = take()?;
        if piece.type_ != NONE && piece.value.is_empty() {
            return Some(Form { target, kind: piece.type_, bytes: Arc::new(bytes) });
        }
        bytes.extend(piece.value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_kept_in_one_form() {
        let offered: Vec<(Atom, String)> =
            ["TARGETS", "image/bmp", "image/png", "text/html", "image/x-icon", "SAVE_TARGETS"]
                .iter()
                .zip(1..)
                .map(|(name, atom)| (atom, name.to_string()))
                .collect();
        assert_eq!(worth_keeping(&offered), [4, 3]);
    }
}
