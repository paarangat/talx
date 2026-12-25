//! A whole paste with stand-ins for `wl-copy`, `wl-paste` and `wtype`, which no build machine has.
//! The stand-ins are found through `PATH`, so each test runs again in a process of its own.

use super::*;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

const FOLDER: &str = "TALX_STAND_INS";

const WL_COPY: &str = r#"
file="$TALX_STAND_INS/clipboard"
for arg in "$@"; do
  [ "$arg" = --help ] && exit 0
  [ "$arg" = --primary ] && file="$TALX_STAND_INS/primary"
  [ "$arg" = --clear ] && { rm -f "$file"; exit 0; }
done
cat > "$file"
"#;

const WL_PASTE: &str = r#"
file="$TALX_STAND_INS/clipboard"
[ "$1" = --primary ] && { file="$TALX_STAND_INS/primary"; shift; }
[ -f "$file" ] || exit 1
[ "$1" = --list-types ] && { echo "text/plain;charset=utf-8"; exit 0; }
cat "$file"
"#;

/// Notes which keys were pressed and what an app would have found on the clipboard just then.
const WTYPE: &str = r#"
{ echo "$@"; [ "$1" = - ] && cat || cat "$TALX_STAND_INS/clipboard"; echo; } >> "$TALX_STAND_INS/pressed"
"#;

/// Runs `test` with the stand-ins installed. `name` is the test's own name.
fn with_stand_ins(name: &str, helpers: &[(&str, &str)], test: impl FnOnce(PathBuf)) {
    if let Some(folder) = std::env::var_os(FOLDER) {
        return test(folder.into());
    }
    let folder = std::env::temp_dir().join(format!("talx-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for (program, script) in helpers {
        let file = folder.join(program);
        std::fs::write(&file, format!("#!/bin/sh{script}")).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = std::env::var("PATH").unwrap();
    let ran = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("linux::wayland::tests::{name}"), "--nocapture"])
        .env(FOLDER, &folder)
        .env("PATH", format!("{}:{path}", folder.display()))
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .status()
        .unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(ran.success());
}

fn request(text: &str) -> Insert {
    Insert { text: text.into(), method: PasteMethod::Paste, restore_clipboard: true, press_enter: false }
}

fn read(folder: &std::path::Path, file: &str) -> Option<String> {
    std::fs::read_to_string(folder.join(file)).ok()
}

#[test]
fn pasting_leaves_the_clipboard_as_it_was() {
    let helpers = [("wl-copy", WL_COPY), ("wl-paste", WL_PASTE), ("wtype", WTYPE)];
    with_stand_ins("pasting_leaves_the_clipboard_as_it_was", &helpers, |folder| {
        std::fs::write(folder.join("clipboard"), "copied earlier").unwrap();
        let session = Session::for_test(Desktop::Other, true);

        assert_eq!(insert(&session, &request("Hello Sam.")), Inserted::Pasted);

        let pressed = read(&folder, "pressed").unwrap();
        assert_eq!(pressed, "-M shift -k Insert -m shift\nHello Sam.\n");
        assert_eq!(read(&folder, "clipboard").as_deref(), Some("copied earlier"));
        // Nothing was selected before, so nothing may look selected now.
        assert_eq!(read(&folder, "primary"), None);
    });
}

#[test]
fn text_is_copied_where_nothing_can_press_keys() {
    let helpers = [("wl-copy", WL_COPY), ("wl-paste", WL_PASTE), ("wtype", "\nexit 1\n")];
    with_stand_ins("text_is_copied_where_nothing_can_press_keys", &helpers, |folder| {
        // GNOME refuses wtype, and on the other one the helper itself fails.
        for desktop in [Desktop::Gnome, Desktop::Other] {
            let session = Session::for_test(desktop, true);
            std::fs::write(folder.join("clipboard"), "copied earlier").unwrap();
            let inserted = insert(&session, &request("Hello Sam."));
            assert_eq!(inserted, Inserted::Copied(Some(ProblemKind::PasteBlocked)), "{desktop:?}");
            assert_eq!(read(&folder, "clipboard").as_deref(), Some("Hello Sam."), "{desktop:?}");
        }
    });
}
