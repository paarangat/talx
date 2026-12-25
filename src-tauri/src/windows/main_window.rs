//! The main window. It is made hidden at start and only hides when it is closed, so opening it
//! takes no time and never shows an empty frame.

use parking_lot::Mutex;
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use talx_core::{Navigate, Theme};
use tauri::{
    webview::{Color, PageLoadEvent},
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};
use tauri_plugin_window_state::AppHandleExt;

pub const LABEL: &str = "main";

/// The page is there and can be shown.
static LOADED: AtomicBool = AtomicBool::new(false);
/// Somebody wants the window: where to go once it is up. An empty place means "where it was".
static WANTED: Mutex<Option<String>> = Mutex::new(None);

/// `--ground` in `tokens.css`. The window has this colour before the page draws, so nothing
/// flashes.
const LIGHT: Color = Color(0xd8, 0xe1, 0xde, 0xff);
const DARK: Color = Color(0x1c, 0x28, 0x2b, 0xff);

/// How long the web view of a Talx that just closed may stand in the way of a new one.
const PATIENCE: Duration = Duration::from_secs(15);

pub fn create(app: &AppHandle, theme: Theme) -> tauri::Result<()> {
    LOADED.store(false, Ordering::SeqCst);
    let window = build_patiently(app, theme)?;
    window.set_background_color(Some(ground(window.theme().unwrap_or(tauri::Theme::Light))))?;

    // A page that does not load must still lead to a window people can see and close.
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(3));
        if !LOADED.load(Ordering::SeqCst) {
            log::warn!("the main window took more than 3 seconds to load");
            loaded(&app);
        }
    });
    Ok(())
}

/// On Windows the web view runs in processes of its own, which end a moment after Talx does. Until
/// then Windows answers "in use", so opening Talx right after closing it needs a second try.
fn build_patiently(app: &AppHandle, theme: Theme) -> tauri::Result<WebviewWindow> {
    let until = Instant::now() + PATIENCE;
    loop {
        match build(app, theme) {
            Err(e) if cfg!(windows) && Instant::now() < until => {
                log::warn!("no window yet, trying again: {e}");
                std::thread::sleep(Duration::from_millis(500));
            }
            done => return done,
        }
    }
}

fn build(app: &AppHandle, theme: Theme) -> tauri::Result<WebviewWindow> {
    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title("Talx")
        .inner_size(1120.0, 760.0)
        .min_inner_size(720.0, 520.0)
        .prevent_overflow()
        .center()
        .visible(false)
        .theme(system_theme(theme))
        .on_page_load(|window, page| {
            if page.event() == PageLoadEvent::Finished {
                loaded(window.app_handle());
            }
        });
    // The sidebar starts under the traffic lights; their middle is 26 px from the top and left.
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(19.0, 24.0));
    builder.build()
}

fn loaded(app: &AppHandle) {
    LOADED.store(true, Ordering::SeqCst);
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || open(&handle, Duration::from_millis(300)));
}

/// Shows the window and goes to a place in it, such as "settings/voice". An empty place leaves
/// people where they were.
pub fn show(app: &AppHandle, to: &str) {
    *WANTED.lock() = Some(to.to_owned());
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if LOADED.load(Ordering::SeqCst) {
            open(&handle, Duration::ZERO);
        }
    });
}

/// On the main thread. `settling` is how long a page that just arrived needs until it listens.
fn open(app: &AppHandle, settling: Duration) {
    let Some(to) = WANTED.lock().take() else {
        return;
    };
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    #[cfg(target_os = "macos")]
    {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
        let _ = app.show();
    }
    let shown = window.show().and_then(|()| window.unminimize()).and_then(|()| window.set_focus());
    if let Err(e) = shown {
        log::error!("the main window did not open: {e}");
    }
    if to.is_empty() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(settling);
        let _ = app.emit_to(LABEL, "navigate", Navigate { to });
    });
}

/// Puts the window away. Talx keeps running.
pub fn hide(app: &AppHandle) {
    *WANTED.lock() = None;
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        // A full-screen window that is hidden leaves an empty black space behind on macOS.
        if cfg!(target_os = "macos") && window.is_fullscreen().unwrap_or(false) {
            let _ = window.set_fullscreen(false);
            std::thread::sleep(Duration::from_millis(800));
        }
        let _ = app.save_window_state(crate::REMEMBERED);
        let _ = window.hide();
        #[cfg(target_os = "macos")]
        {
            // Gives the keyboard back to the app before, and takes the icon out of the Dock.
            let _ = app.hide();
            let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
        }
    });
}

/// Follows the theme in the settings.
pub fn dress(app: &AppHandle, theme: Theme) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let _ = window.set_theme(system_theme(theme));
    paint(app, window.theme().unwrap_or(tauri::Theme::Light));
}

pub fn paint(app: &AppHandle, theme: tauri::Theme) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _: tauri::Result<()> = WebviewWindow::set_background_color(&window, Some(ground(theme)));
    }
}

fn ground(theme: tauri::Theme) -> Color {
    match theme {
        tauri::Theme::Dark => DARK,
        _ => LIGHT,
    }
}

fn system_theme(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}
