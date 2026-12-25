//! The clipboard on Wayland. `wl-copy` works everywhere, even on GNOME, but has to be installed.
//! Without it we use what the compositor offers to programs in the background, and on GNOME the
//! clipboard of its built-in X server, which GNOME keeps in step with its own.

use crate::system::tools::{self, TIMEOUT};
use arboard::{Clipboard, GetExtLinux, ImageData, LinuxClipboardKind, SetExtLinux};
use parking_lot::Mutex;
use std::sync::OnceLock;

const TEXT: &str = "text/plain;charset=utf-8";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// What Ctrl+C fills.
    Clipboard,
    /// What selecting text fills, and the middle mouse button pastes.
    Primary,
}

impl Kind {
    fn args<'a>(self, args: &[&'a str]) -> Vec<&'a str> {
        let kind = (self == Kind::Primary).then_some("--primary");
        kind.into_iter().chain(args.iter().copied()).collect()
    }

    fn native(self) -> LinuxClipboardKind {
        match self {
            Kind::Clipboard => LinuxClipboardKind::Clipboard,
            Kind::Primary => LinuxClipboardKind::Primary,
        }
    }
}

/// What was there before. `wl-copy` can offer one form of a thing, so one form is kept.
pub enum Saved {
    Nothing,
    Bytes { form: String, bytes: Vec<u8> },
    Picture(ImageData<'static>),
}

/// `passing` asks clipboard managers not to keep it.
pub fn write(kind: Kind, text: &str, passing: bool) -> bool {
    if tools::has("wl-copy") {
        let sensitive = (passing && knows_sensitive()).then_some("--sensitive");
        let args: Vec<&str> = sensitive.into_iter().chain(["--type", TEXT]).collect();
        return tools::feed("wl-copy", &kind.args(&args), text.as_bytes(), TIMEOUT);
    }
    let written = with_native(|clipboard| {
        let set = clipboard.set().clipboard(kind.native());
        let set = if passing { set.exclude_from_history() } else { set };
        set.text(text)
    });
    written.is_some()
}

pub fn read_text(kind: Kind) -> Option<String> {
    if tools::has("wl-paste") {
        let bytes = tools::read("wl-paste", &kind.args(&["--no-newline", "--type", "text"]), TIMEOUT)?;
        return String::from_utf8(bytes).ok();
    }
    with_native(|clipboard| clipboard.get().clipboard(kind.native()).text())
}

pub fn save(kind: Kind) -> Saved {
    if tools::has("wl-paste") {
        let forms = tools::read_text("wl-paste", &kind.args(&["--list-types"])).unwrap_or_default();
        let Some(form) = best_form(&forms) else { return Saved::Nothing };
        return match tools::read("wl-paste", &kind.args(&["--no-newline", "--type", form]), TIMEOUT) {
            Some(bytes) => Saved::Bytes { form: form.into(), bytes },
            None => Saved::Nothing,
        };
    }
    if let Some(text) = read_text(kind) {
        return Saved::Bytes { form: TEXT.into(), bytes: text.into_bytes() };
    }
    with_native(|clipboard| clipboard.get().clipboard(kind.native()).image())
        .map_or(Saved::Nothing, Saved::Picture)
}

pub fn restore(kind: Kind, saved: Saved) {
    let restored = match saved {
        Saved::Nothing if tools::has("wl-copy") => tools::run("wl-copy", &kind.args(&["--clear"])),
        Saved::Nothing => {
            with_native(|clipboard| clipboard.set().clipboard(kind.native()).text("")).is_some()
        }
        Saved::Bytes { form, bytes } if tools::has("wl-copy") => {
            tools::feed("wl-copy", &kind.args(&["--type", &form]), &bytes, TIMEOUT)
        }
        Saved::Bytes { bytes, .. } => String::from_utf8(bytes).is_ok_and(|text| write(kind, &text, false)),
        Saved::Picture(picture) => {
            with_native(|clipboard| clipboard.set().clipboard(kind.native()).image(picture)).is_some()
        }
    };
    if !restored {
        log::warn!("could not put the old clipboard back");
    }
}

/// Files first, because their list also looks like text; then text, because a table also comes as
/// a picture of itself.
fn best_form(offered: &str) -> Option<&str> {
    const BEST: &[&str] = &["text/uri-list", TEXT, "UTF8_STRING", "text/plain", "image/png"];
    let offered: Vec<&str> = offered.lines().map(str::trim).filter(|form| !form.is_empty()).collect();
    let best = BEST.iter().find_map(|best| offered.iter().find(|form| *form == best));
    let picture = || offered.iter().find(|form| form.starts_with("image/"));
    best.or_else(picture).or(offered.first()).copied()
}

/// Newer versions can mark a copy as private. Older ones stop with an error when asked to.
fn knows_sensitive() -> bool {
    static KNOWS: OnceLock<bool> = OnceLock::new();
    *KNOWS.get_or_init(|| {
        tools::read_text("wl-copy", &["--help"]).is_some_and(|help| help.contains("--sensitive"))
    })
}

/// Kept for good: a copied text disappears together with the program that offers it.
fn with_native<T>(act: impl FnOnce(&mut Clipboard) -> Result<T, arboard::Error>) -> Option<T> {
    static NATIVE: Mutex<Option<Clipboard>> = Mutex::new(None);
    let mut native = NATIVE.lock();
    if native.is_none() {
        *native = Clipboard::new().inspect_err(|error| log::warn!("no clipboard: {error}")).ok();
    }
    match act(native.as_mut()?) {
        Ok(value) => Some(value),
        Err(arboard::Error::ContentNotAvailable) => None,
        Err(error) => {
            log::warn!("the clipboard did not answer: {error}");
            *native = None;
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::best_form;

    #[test]
    fn the_most_useful_form_is_kept() {
        assert_eq!(best_form("text/html\nimage/png\nimage/bmp\n"), Some("image/png"));
        assert_eq!(
            best_form("text/html\nimage/png\ntext/plain;charset=utf-8\nUTF8_STRING\n"),
            Some("text/plain;charset=utf-8")
        );
        assert_eq!(best_form("text/plain\ntext/uri-list\n"), Some("text/uri-list"));
        assert_eq!(best_form("image/tiff\n"), Some("image/tiff"));
        assert_eq!(best_form("application/x-drawing\n"), Some("application/x-drawing"));
        assert_eq!(best_form(""), None);
    }
}
