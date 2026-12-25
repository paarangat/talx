//! Questions to the accessibility interface of other apps. Those apps answer themselves, or do
//! not, so each question gets a thread and a time limit.

use super::os::{self, Com};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationElement, IUIAutomationTextPattern, UIA_TextPatternId,
};

const PATIENCE: Duration = Duration::from_millis(400);
/// So many unanswered questions mean that asking more only costs threads.
const MOST_OPEN: usize = 3;
/// Keeps a "select all" in a huge file quick. A longer selection is copied instead.
const MOST_TEXT: i32 = 200_000;

static OPEN: AtomicUsize = AtomicUsize::new(0);

pub struct Answer<T> {
    from: Option<Receiver<Option<T>>>,
    until: Instant,
}

impl<T> Answer<T> {
    pub fn wait(self) -> Option<T> {
        let left = self.until.saturating_duration_since(Instant::now());
        self.from?.recv_timeout(left).ok()?
    }
}

pub enum Selection {
    Text(String),
    Password,
    Unknown,
}

pub fn is_password() -> Answer<bool> {
    ask(|element| {
        // SAFETY: a call on a live interface, on the thread that made it.
        unsafe { element.CurrentIsPassword() }.ok().map(|b| b.as_bool())
    })
}

pub fn selection() -> Answer<Selection> {
    ask(|element| {
        // SAFETY: as above.
        if unsafe { element.CurrentIsPassword() }.is_ok_and(|b| b.as_bool()) {
            return Some(Selection::Password);
        }
        let text = selected_in(element).filter(|t| !t.is_empty());
        Some(text.map_or(Selection::Unknown, Selection::Text))
    })
}

fn selected_in(element: &IUIAutomationElement) -> Option<String> {
    // SAFETY: calls on live interfaces, on the thread that made them.
    unsafe {
        let pattern: IUIAutomationTextPattern = element.GetCurrentPatternAs(UIA_TextPatternId).ok()?;
        let ranges = pattern.GetSelection().ok()?;
        let mut parts = Vec::new();
        // More than one range is a column selection.
        for i in 0..ranges.Length().ok()? {
            let text = ranges.GetElement(i).ok()?.GetText(MOST_TEXT).ok()?;
            if text.len() >= MOST_TEXT as usize {
                // Cut off. Whoever replaces the selection would lose the rest of it.
                return None;
            }
            parts.push(text.to_string());
        }
        Some(parts.join("\n"))
    }
}

/// Asks the element that has the keyboard focus.
fn ask<T: Send + 'static>(
    question: impl FnOnce(&IUIAutomationElement) -> Option<T> + Send + 'static,
) -> Answer<T> {
    let until = Instant::now() + PATIENCE;
    if OPEN.fetch_add(1, Ordering::Relaxed) >= MOST_OPEN {
        OPEN.fetch_sub(1, Ordering::Relaxed);
        return Answer { from: None, until };
    }
    let from = os::on_thread(move || {
        // Stays until the element is gone.
        let _com = Com::start();
        let answer = focused().and_then(|element| question(&element));
        OPEN.fetch_sub(1, Ordering::Relaxed);
        answer
    });
    if from.is_none() {
        OPEN.fetch_sub(1, Ordering::Relaxed);
    }
    Answer { from, until }
}

fn focused() -> Option<IUIAutomationElement> {
    // SAFETY: COM runs on this thread, see `ask`.
    unsafe {
        let all: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
        // Lets the thread end soon after we have stopped waiting for it.
        let limit = PATIENCE.as_millis() as u32;
        let _ = all.SetConnectionTimeout(limit);
        let _ = all.SetTransactionTimeout(limit);
        all.GetFocusedElement().ok()
    }
}
