//! Asking other apps about their text cursor through the accessibility interface.

use super::rules::{self, Focus};
use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFRetained, CFString, CFType};
use std::ptr::{null, NonNull};
use std::time::{Duration, Instant};

/// Every question waits for the other app. One that hangs must not take Talx with it.
const ANSWER_WITHIN: f32 = 0.5;

/// For the walk from the cursor up to the web page around it.
const WALK_WITHIN: Duration = Duration::from_millis(500);
const WALK_AT_MOST: usize = 60;

pub enum Selection {
    Text(String),
    Nothing,
    /// The app does not say. Copying is the only way to find out.
    Unknown,
}

pub fn focus(pid: i32) -> Focus {
    let Some(element) = focused(pid) else {
        return Focus::Unknown;
    };
    let role = element.text("AXRole").unwrap_or_default();
    rules::focus(&role, element.text("AXSubrole").as_deref())
}

pub fn selection(pid: i32) -> Selection {
    let Some(element) = focused(pid) else {
        return Selection::Unknown;
    };
    let selected = element.text("AXSelectedText");
    if let Some(text) = selected.as_ref().filter(|text| !text.is_empty()) {
        return Selection::Text(text.clone());
    }
    if let Some(page) = element.web_page() {
        return match page.page_selection().filter(|text| !text.is_empty()) {
            Some(text) => Selection::Text(text),
            None => Selection::Unknown,
        };
    }
    // Only a text field that did answer is taken at its word.
    let role = element.text("AXRole").unwrap_or_default();
    match selected {
        Some(_) if rules::focus(&role, None) == Focus::Text => Selection::Nothing,
        _ => Selection::Unknown,
    }
}

struct Element(CFRetained<AXUIElement>);

fn focused(pid: i32) -> Option<Element> {
    // SAFETY: any process id is fine; a wrong one only makes later questions fail.
    let app = Element::new(unsafe { AXUIElement::new_application(pid) });
    app.element("AXFocusedUIElement")
}

impl Element {
    /// The time limit does not pass on to other elements, so each one gets it here.
    fn new(element: CFRetained<AXUIElement>) -> Self {
        // SAFETY: a plain setter on an element we own.
        unsafe { element.set_messaging_timeout(ANSWER_WITHIN) };
        Self(element)
    }

    fn value(&self, attribute: &str) -> Option<CFRetained<CFType>> {
        let mut value: *const CFType = null();
        let attribute = CFString::from_str(attribute);
        // SAFETY: `value` outlives the call, which either fills it with a reference that is ours
        // to release or leaves it alone.
        let error = unsafe {
            self.0
                .copy_attribute_value(&attribute, NonNull::from(&mut value))
        };
        // SAFETY: as above.
        unsafe { owned(value) }.filter(|_| error == AXError::Success)
    }

    fn text(&self, attribute: &str) -> Option<String> {
        Some(
            self.value(attribute)?
                .downcast::<CFString>()
                .ok()?
                .to_string(),
        )
    }

    fn element(&self, attribute: &str) -> Option<Element> {
        Some(Element::new(
            self.value(attribute)?.downcast::<AXUIElement>().ok()?,
        ))
    }

    /// The web page this element is part of, or is itself.
    fn web_page(&self) -> Option<Element> {
        let started = Instant::now();
        let mut current = Element(self.0.clone());
        for _ in 0..WALK_AT_MOST {
            if current.text("AXRole").as_deref() == Some("AXWebArea") {
                return Some(current);
            }
            if started.elapsed() > WALK_WITHIN {
                return None;
            }
            current = current.element("AXParent")?;
        }
        None
    }

    /// Text selected on a web page, outside of any input field. Safari and Chrome both answer
    /// this, though Apple does not document it.
    fn page_selection(&self) -> Option<String> {
        let range = self.value("AXSelectedTextMarkerRange")?;
        let question = CFString::from_str("AXStringForTextMarkerRange");
        let mut value: *const CFType = null();
        let to = NonNull::from(&mut value);
        // SAFETY: `value` outlives the call, which either fills it with a reference that is ours
        // to release or leaves it alone. The range came from this same element.
        let error = unsafe {
            self.0
                .copy_parameterized_attribute_value(&question, &range, to)
        };
        // SAFETY: as above.
        let text = unsafe { owned(value) }.filter(|_| error == AXError::Success)?;
        Some(text.downcast::<CFString>().ok()?.to_string())
    }
}

/// # Safety
/// `value` is null or a reference that the caller has to release.
unsafe fn owned(value: *const CFType) -> Option<CFRetained<CFType>> {
    // SAFETY: promised by the caller.
    NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) })
}
