//! Starting Talx at login: a small file in the place all desktops look at.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

const FILE: &str = "com.talx.app.desktop";

pub fn set_launch_at_login(on: bool, exe: &Path) -> bool {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let Some(dir) = config_dir(var) else { return false };
    let result = if on { write(&dir, &lasting_path(exe, var)) } else { remove(&dir) };
    if let Err(error) = &result {
        log::warn!("could not change the login entry: {error}");
    }
    result.is_ok()
}

fn config_dir(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let config = var("XDG_CONFIG_HOME").map(PathBuf::from);
    Some(config.or_else(|| Some(PathBuf::from(var("HOME")?).join(".config")))?.join("autostart"))
}

/// An AppImage runs from a folder that is gone after it closes, so its own file is the one to start.
fn lasting_path(exe: &Path, var: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    match (var("APPIMAGE"), var("APPDIR")) {
        (Some(image), Some(dir)) if exe.starts_with(&dir) => image.into(),
        _ => exe.into(),
    }
}

fn write(dir: &Path, exe: &Path) -> std::io::Result<()> {
    let exe = exe.to_str().ok_or_else(|| std::io::Error::other("the path of Talx is not plain text"))?;
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(FILE), entry(exe))
}

fn remove(dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(dir.join(FILE)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn entry(exe: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Talx\nComment=Dictation\nExec={}\nIcon=com.talx.app\n\
         Terminal=false\nX-GNOME-Autostart-enabled=true\n",
        quote(exe)
    )
}

/// Quoted as the Desktop Entry specification asks. A backslash is read twice, first as part of the
/// file and then as part of the command, so each one is written twice; a percent sign would start
/// a placeholder.
fn quote(path: &str) -> String {
    let mut quoted = String::from("\"");
    for c in path.chars() {
        match c {
            '\\' => quoted.push_str(r"\\\\"),
            '"' | '`' | '$' => quoted.extend(['\\', '\\', c]),
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unusual_paths_are_quoted() {
        assert_eq!(quote("/opt/My Apps/talx"), r#""/opt/My Apps/talx""#);
        assert_eq!(quote(r"/a$b\100%"), r#""/a\\$b\\\\100%%""#);
    }

    #[test]
    fn an_appimage_starts_its_own_file() {
        let var = |name: &str| match name {
            "APPIMAGE" => Some("/home/sam/Talx.AppImage".into()),
            "APPDIR" => Some("/tmp/.mount_talx".into()),
            _ => None,
        };
        assert_eq!(
            lasting_path(Path::new("/tmp/.mount_talx/usr/bin/talx"), var),
            Path::new("/home/sam/Talx.AppImage")
        );
        // Started from inside another AppImage, a terminal for instance: those variables are not ours.
        assert_eq!(lasting_path(Path::new("/usr/bin/talx"), var), Path::new("/usr/bin/talx"));
    }

    #[test]
    fn on_and_off() {
        let dir = std::env::temp_dir().join(format!("talx-autostart-{}", std::process::id()));
        write(&dir, Path::new("/usr/bin/talx")).unwrap();
        assert!(std::fs::read_to_string(dir.join(FILE)).unwrap().contains("Exec=\"/usr/bin/talx\"\n"));
        remove(&dir).unwrap();
        assert!(!dir.join(FILE).exists());
        // Off twice is still off.
        remove(&dir).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }
}
