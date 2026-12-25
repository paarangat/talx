//! The pill: when it shows, how large it is and which screen it is on.
//!
//! Everybody writes down what they want in `WANT` and calls `settle`, which makes the window match
//! on the main thread. So it does not matter in which order size, session and settings change.

use super::{
    desktop,
    place::{place, Area},
};
use parking_lot::Mutex;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use talx_core::{PillAnchor, PillVisibility, SessionPhase, SessionState, Settings};
use tauri::{
    utils::config::BackgroundThrottlingPolicy, webview::PageLoadEvent, AppHandle, Manager, WebviewUrl, Wry,
};

pub const LABEL: &str = "pill";

pub type Builder<'a> = tauri::WebviewWindowBuilder<'a, Wry, AppHandle>;

static WANT: Mutex<Want> = Mutex::new(Want {
    size: (64.0, 26.0),
    anchor: PillAnchor::Bottom,
    show: PillVisibility::Never,
    busy: false,
    area: None,
});
static LOADED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq)]
struct Want {
    /// In pixels of the page, which knows best.
    size: (f64, f64),
    anchor: PillAnchor,
    show: PillVisibility,
    /// Something is happening that the pill tells about.
    busy: bool,
    /// The screen it is on. Kept while busy: a pill that jumps while somebody talks is a nuisance.
    area: Option<Area>,
}

impl Want {
    fn visible(&self) -> bool {
        match self.show {
            PillVisibility::Always => true,
            PillVisibility::WhileTalking => self.busy,
            PillVisibility::Never => false,
        }
    }
}

pub fn create(app: &AppHandle, settings: &Settings) {
    adopt(settings, &mut WANT.lock());
    if WANT.lock().show != PillVisibility::Never {
        build(app);
    }
    // People move to another screen without telling us.
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(2));
        let want = *WANT.lock();
        if want.visible() && !want.busy {
            settle(&app);
        }
    });
}

/// During the first steps there is nothing to talk into yet, so the pill comes afterwards.
fn adopt(settings: &Settings, want: &mut Want) {
    want.anchor = settings.pill.anchor;
    want.show = match settings.pill.show {
        PillVisibility::Always if !settings.onboarding_done => PillVisibility::WhileTalking,
        show => show,
    };
}

/// On the main thread.
fn build(app: &AppHandle) {
    if let Err(e) = desktop::build_pill(app) {
        log::error!("no pill: {e}");
    }
}

pub fn page() -> WebviewUrl {
    WebviewUrl::App("pill.html".into())
}

/// What the pill is on every desktop.
pub fn dress(builder: Builder) -> Builder {
    builder
        .title("Talx")
        .inner_size(64.0, 26.0)
        .visible(false)
        .focused(false)
        .focusable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .maximizable(false)
        .minimizable(false)
        .accept_first_mouse(true)
        // Otherwise the picture freezes while another window has the keyboard, which is always.
        .background_throttling(BackgroundThrottlingPolicy::Disabled)
        .on_page_load(|window, page| {
            if page.event() == PageLoadEvent::Finished {
                LOADED.store(true, Ordering::SeqCst);
                settle(window.app_handle());
            }
        })
}

/// The page says how large it is, in its own pixels.
pub fn size(app: &AppHandle, width: f64, height: f64) {
    // A page that is still loading can measure nothing.
    if width >= 1.0 && height >= 1.0 {
        change(app, |want| want.size = (width, height));
    }
}

pub fn session_changed(app: &AppHandle, state: &SessionState, settings: &Settings) {
    change(app, |want| {
        adopt(settings, want);
        let busy = state.phase != SessionPhase::Idle;
        if busy && !want.busy {
            want.area = None;
        }
        want.busy = busy;
    });
}

pub fn settings_changed(app: &AppHandle, settings: &Settings) {
    change(app, |want| adopt(settings, want));
}

fn change(app: &AppHandle, f: impl FnOnce(&mut Want)) {
    let changed = {
        let mut want = WANT.lock();
        let before = *want;
        f(&mut want);
        *want != before
    };
    if changed {
        settle(app);
    }
}

/// Makes the window match what is wanted.
pub fn settle(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let want = *WANT.lock();
        let Some(window) = handle.get_webview_window(LABEL) else {
            return if want.visible() {
                build_later(handle)
            };
        };
        if !want.visible() {
            desktop::hide_pill(&window);
        } else if LOADED.load(Ordering::SeqCst) {
            let area = if want.busy { want.area.or_else(desktop::free_area) } else { desktop::free_area() };
            let Some(area) = area else {
                return;
            };
            WANT.lock().area = Some(area);
            desktop::show_pill(&window, place(area, want.size, want.anchor), want.anchor);
        }
    });
}

/// The pill was switched on just now. On Windows a new web view needs the messages of the main
/// thread, which may be answering another web view at this moment, so this waits its turn.
fn build_later(app: AppHandle) {
    static BUILDING: AtomicBool = AtomicBool::new(false);
    if BUILDING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        crate::on_main(&app, build);
        BUILDING.store(false, Ordering::SeqCst);
    });
}
