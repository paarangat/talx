//! The pill on macOS: a panel, the only kind of window that can be clicked while another app keeps
//! the keyboard, and that shows above full-screen apps.

use super::{
    pill,
    place::{Area, Rect},
};
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_foundation::{NSAppleEventManager, NSPoint, NSRect, NSSize};
use talx_core::PillAnchor;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_nspanel::{CollectionBehavior, ManagerExt, PanelBuilder, PanelLevel, StyleMask};

mod panel {
    use tauri::Manager;

    tauri_nspanel::tauri_panel! {
        panel!(PillPanel {
            config: {
                can_become_key_window: false,
                can_become_main_window: false,
                is_floating_panel: true
            }
        })
    }
}

pub fn prepare() {}

pub fn use_parent_console() {}

/// macOS starts login items without arguments, and says it in the event that opens the app. Only
/// answers while the app is starting.
pub fn opened_at_login() -> bool {
    const OPENED: u32 = u32::from_be_bytes(*b"oapp");
    const DETAILS: u32 = u32::from_be_bytes(*b"prdt");
    const LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");
    let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else {
        return false;
    };
    let details = event.paramDescriptorForKeyword(DETAILS);
    event.eventID() == OPENED && details.is_some_and(|d| d.enumCodeValue() == LOGIN_ITEM)
}

pub fn build_pill(app: &AppHandle) -> tauri::Result<()> {
    let everywhere = CollectionBehavior::new()
        .can_join_all_spaces()
        .full_screen_auxiliary()
        .stationary()
        .ignores_cycle();
    let panel = PanelBuilder::<_, panel::PillPanel<_>>::new(app, pill::LABEL)
        .url(pill::page())
        .with_window(pill::dress)
        .level(PanelLevel::Status)
        .collection_behavior(everywhere)
        .style_mask(StyleMask::empty().borderless().nonactivating_panel())
        .hides_on_deactivate(false)
        .has_shadow(false)
        .transparent(true)
        .build()?;
    // Closing the main window hides the app, to give the keyboard back. The pill stays.
    panel.as_panel().setCanHide(false);
    Ok(())
}

/// The screen people work on, in points with the origin at the top left of the first screen.
pub fn free_area() -> Option<Area> {
    let main_thread = MainThreadMarker::new()?;
    let free = NSScreen::mainScreen(main_thread)?.visibleFrame();
    let rect = Rect {
        x: free.origin.x,
        y: first_screen_height(main_thread)? - free.origin.y - free.size.height,
        width: free.size.width,
        height: free.size.height,
    };
    Some(Area { rect, scale: 1.0 })
}

/// macOS counts from the bottom of this screen upwards.
fn first_screen_height(main_thread: MainThreadMarker) -> Option<f64> {
    Some(NSScreen::screens(main_thread).firstObject()?.frame().size.height)
}

pub fn show_pill(window: &WebviewWindow, at: Rect, _: PillAnchor) {
    let main_thread = MainThreadMarker::new();
    let (Ok(panel), Some(height)) =
        (window.app_handle().get_webview_panel(pill::LABEL), main_thread.and_then(first_screen_height))
    else {
        return;
    };
    let origin = NSPoint::new(at.x, height - at.y - at.height);
    // Size and place in one step, or the pill would jump while it grows.
    panel.as_panel().setFrame_display(NSRect::new(origin, NSSize::new(at.width, at.height)), true);
    if !panel.is_visible() {
        panel.show();
    }
}

pub fn hide_pill(window: &WebviewWindow) {
    if let Ok(panel) = window.app_handle().get_webview_panel(pill::LABEL) {
        panel.hide();
    }
}
