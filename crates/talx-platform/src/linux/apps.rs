//! What an app is called, from the `.desktop` files that menus are made of, and which apps are
//! terminals.

use super::chord::Chord;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use talx_core::AppRef;

/// How old the list may be when an app is not in it, before we look for newly installed ones.
const STALE: Duration = Duration::from_secs(60);

/// Lower-case `WM_CLASS` or Wayland app id.
const TERMINALS: &[&str] = &[
    "alacritty",
    "app.devsuite.ptyxis",
    "blackbox",
    "com.gexperts.tilix",
    "com.mitchellh.ghostty",
    "com.raggesilver.blackbox",
    "com.system76.cosmicterm",
    "contour",
    "cool-retro-term",
    "deepin-terminal",
    "dev.warp.warp",
    "foot",
    "footclient",
    "ghostty",
    "gnome-terminal",
    "gnome-terminal-server",
    "guake",
    "hyper",
    "io.elementary.terminal",
    "kgx",
    "kitty",
    "konsole",
    "lxterminal",
    "mate-terminal",
    "org.contourterminal.contour",
    "org.gnome.console",
    "org.gnome.ptyxis",
    "org.gnome.terminal",
    "org.kde.konsole",
    "org.kde.yakuake",
    "org.wezfurlong.wezterm",
    "ptyxis",
    "qterminal",
    "rio",
    "sakura",
    "st",
    "st-256color",
    "tabby",
    "terminator",
    "terminology",
    "termite",
    "tilda",
    "tilix",
    "warp",
    "wezterm",
    "xfce4-terminal",
    "yakuake",
];

/// Terminals from before Ctrl+Shift+V. They only know Shift+Insert.
const OLD_TERMINALS: &[&str] = &["rxvt", "urxvt", "uxterm", "xterm"];

pub fn is_terminal(id: &str) -> bool {
    TERMINALS.contains(&id) || OLD_TERMINALS.contains(&id)
}

pub fn paste_chord(id: &str) -> Chord {
    if OLD_TERMINALS.contains(&id) {
        Chord::SHIFT_INSERT
    } else if TERMINALS.contains(&id) {
        Chord::PASTE_IN_TERMINAL
    } else {
        Chord::PASTE
    }
}

/// `class` is what the window calls its app, `instance` a second name some windows have.
pub fn app_ref(class: &str, instance: Option<&str>) -> AppRef {
    let id = class.to_lowercase();
    let instance = instance.map(str::to_lowercase);
    let names = [Some(id.as_str()), instance.as_deref()];
    let name = installed(|index| names.iter().flatten().find_map(|name| index.get(*name).cloned()));
    AppRef { name: name.unwrap_or_else(|| readable(class)), id }
}

/// Sorted by name, each app once.
pub fn tidy(mut apps: Vec<AppRef>) -> Vec<AppRef> {
    apps.sort_by_cached_key(|app| (app.name.to_lowercase(), app.id.clone()));
    apps.dedup_by(|a, b| a.id == b.id);
    apps
}

/// From "org.example.photo-viewer" to "Photo-viewer", for apps without a `.desktop` file.
fn readable(class: &str) -> String {
    let last = class.rsplit('.').find(|part| !part.is_empty()).unwrap_or(class);
    let mut chars = last.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

type Index = HashMap<String, String>;

/// Looks something up in the list of installed apps, and once more in a fresh list if it is new.
fn installed<T>(look: impl Fn(&Index) -> Option<T>) -> Option<T> {
    static CACHE: Mutex<Option<(Instant, Index)>> = Mutex::new(None);
    let mut cache = CACHE.lock();
    if let Some((built, index)) = cache.as_ref() {
        let found = look(index);
        if found.is_some() || built.elapsed() < STALE {
            return found;
        }
    }
    let index = index(&desktop_files(&data_dirs()));
    let found = look(&index);
    *cache = Some((Instant::now(), index));
    found
}

fn data_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let own = std::env::var_os("XDG_DATA_HOME").map_or_else(|| home.join(".local/share"), PathBuf::from);
    let shared = std::env::var_os("XDG_DATA_DIRS").filter(|dirs| !dirs.is_empty());
    let shared = shared.unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut dirs = vec![own.clone()];
    dirs.extend(std::env::split_paths(&shared));
    // Not everywhere part of the variable, for example right after installing Flatpak.
    dirs.push(own.join("flatpak/exports/share"));
    dirs.push("/var/lib/flatpak/exports/share".into());
    dirs.push("/var/lib/snapd/desktop".into());
    dirs
}

fn desktop_files(data_dirs: &[PathBuf]) -> Vec<Entry> {
    let files = |dir: &PathBuf| std::fs::read_dir(dir.join("applications")).into_iter().flatten().flatten();
    data_dirs
        .iter()
        .flat_map(files)
        .map(|file| file.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "desktop"))
        .filter_map(|path| parse(&path, &std::fs::read_to_string(&path).ok()?))
        .collect()
}

#[derive(Debug, PartialEq)]
struct Entry {
    file: String,
    name: String,
    window_class: Option<String>,
    program: Option<String>,
    /// Not in menus. Often a helper that shares its program with the real app.
    hidden: bool,
}

fn parse(path: &Path, text: &str) -> Option<Entry> {
    // Actions such as "New Window" follow in sections of their own, with names of their own.
    let main = text.lines().skip_while(|line| line.trim() != "[Desktop Entry]").skip(1);
    let fields: HashMap<&str, &str> = main
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim(), value.trim()))
        .collect();
    let program = fields.get("Exec").and_then(|exec| {
        let first = exec.split_whitespace().next()?.trim_matches('"');
        Some(Path::new(first).file_name()?.to_str()?.to_lowercase())
    });
    let on = |key| fields.get(key) == Some(&"true");
    if on("Hidden") {
        return None;
    }
    Some(Entry {
        file: path.file_stem()?.to_str()?.to_lowercase(),
        name: fields.get("Name").filter(|name| !name.is_empty())?.to_string(),
        window_class: fields.get("StartupWMClass").map(|class| class.to_lowercase()),
        // These start other programs, so they say nothing about the app.
        program: program
            .filter(|p| !matches!(p.as_str(), "env" | "sh" | "bash" | "flatpak" | "snap" | "python3")),
        hidden: on("NoDisplay"),
    })
}

/// Everything a window may call itself, best evidence first: earlier names are not replaced.
fn index(entries: &[Entry]) -> Index {
    let mut index = Index::new();
    let evidence: [fn(&Entry) -> Option<&str>; 4] = [
        |e| e.window_class.as_deref(),
        |e| Some(&e.file),
        |e| e.file.rsplit('.').next(),
        |e| e.program.as_deref(),
    ];
    for key in evidence {
        for hidden in [false, true] {
            for entry in entries.iter().filter(|e| e.hidden == hidden) {
                if let Some(key) = key(entry) {
                    index.entry(key.to_string()).or_insert_with(|| entry.name.clone());
                }
            }
        }
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(file: &str, text: &str) -> Entry {
        parse(Path::new(file), text).expect("a usable file")
    }

    #[test]
    fn windows_find_their_app() {
        let entries = [
            entry("/a/code-url-handler.desktop", "[Desktop Entry]\nName=Code - URL Handler\nExec=/usr/share/code/code --open-url %U\nNoDisplay=true\nStartupWMClass=Code\n"),
            entry("/a/code.desktop", "[Desktop Entry]\nName=Visual Studio Code\nName[de]=VS Code auf Deutsch\nExec=/usr/share/code/code %F\nStartupWMClass=Code\n[Desktop Action new-empty-window]\nName=New Empty Window\n"),
            entry("/a/org.gnome.TextEditor.desktop", "[Desktop Entry]\nName=Text Editor\nExec=gnome-text-editor %U\n"),
            entry("/a/org.mozilla.firefox.desktop", "[Desktop Entry]\nName=Firefox\nExec=/usr/bin/flatpak run org.mozilla.firefox\n"),
        ];
        let index = index(&entries);
        let name = |class: &str| index.get(class).map(String::as_str);
        assert_eq!(name("code"), Some("Visual Studio Code"));
        assert_eq!(name("org.gnome.texteditor"), Some("Text Editor"));
        assert_eq!(name("gnome-text-editor"), Some("Text Editor"));
        assert_eq!(name("firefox"), Some("Firefox"));
        assert_eq!(name("flatpak"), None);
    }

    #[test]
    fn removed_and_nameless_entries_are_ignored() {
        assert_eq!(parse(Path::new("a.desktop"), "[Desktop Entry]\nName=Gone\nHidden=true\n"), None);
        assert_eq!(parse(Path::new("a.desktop"), "[Desktop Entry]\nExec=a\n"), None);
    }

    #[test]
    fn unknown_apps_still_get_a_readable_name() {
        assert_eq!(readable("org.example.Viewer"), "Viewer");
        assert_eq!(readable("mpv"), "Mpv");
        assert_eq!(readable(""), "");
    }

    #[test]
    fn terminals_do_not_get_ctrl_v() {
        assert_eq!(paste_chord("org.gnome.console"), Chord::PASTE_IN_TERMINAL);
        assert_eq!(paste_chord("xterm"), Chord::SHIFT_INSERT);
        assert_eq!(paste_chord("firefox"), Chord::PASTE);
        // Compared with lower-case ids, so an entry with a capital would never match.
        assert!(TERMINALS.iter().chain(OLD_TERMINALS).all(|id| *id == id.to_lowercase()));
    }
}
