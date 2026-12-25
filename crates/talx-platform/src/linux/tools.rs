//! Running the small programs a Linux desktop may have installed. None of them may hang Talx, so
//! each gets a deadline, and what the user said goes in on stdin: anybody on the computer can see
//! the command line of a program.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Generous for programs that answer in milliseconds.
pub const TIMEOUT: Duration = Duration::from_secs(2);

pub fn find(name: &str) -> Option<PathBuf> {
    find_in(name, &std::env::var_os("PATH")?, app_dir().as_deref())
}

pub fn has(name: &str) -> bool {
    find(name).is_some()
}

/// Skips the programs packed inside our own AppImage: they are not the ones the user installed.
fn find_in(name: &str, path: &OsStr, app_dir: Option<&Path>) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|dir| app_dir.is_none_or(|app| !dir.starts_with(app)))
        .map(|dir| dir.join(name))
        .find(|file| file.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

/// What the program prints, if it ends in time and without an error.
pub fn read(name: &str, args: &[&str], timeout: Duration) -> Option<Vec<u8>> {
    let mut command = command(name, args)?;
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).spawn().ok()?;
    let mut out = child.stdout.take()?;
    // On a thread of its own: a program that never closes its output must not hold us up.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if out.read_to_end(&mut bytes).is_ok() {
            let _ = tx.send(bytes);
        }
    });
    let deadline = Instant::now() + timeout;
    let ok = finish(&mut child, deadline, name);
    let bytes =
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()).max(Duration::from_millis(50)));
    bytes.ok().filter(|_| ok)
}

pub fn read_text(name: &str, args: &[&str]) -> Option<String> {
    String::from_utf8(read(name, args, TIMEOUT)?).ok()
}

/// Runs the program with `input` on stdin and says whether it worked.
pub fn feed(name: &str, args: &[&str], input: &[u8], timeout: Duration) -> bool {
    let Some(mut command) = command(name, args) else { return false };
    // Its output goes nowhere: `wl-copy` leaves a helper behind that would keep a pipe open.
    let Ok(mut child) = command.stdin(Stdio::piped()).stdout(Stdio::null()).spawn() else { return false };
    if let Some(mut stdin) = child.stdin.take() {
        let input = input.to_vec();
        std::thread::spawn(move || {
            // A program that stops reading early reports the failure itself.
            let _ = stdin.write_all(&input);
        });
    }
    finish(&mut child, Instant::now() + timeout, name)
}

pub fn run(name: &str, args: &[&str]) -> bool {
    feed(name, args, &[], TIMEOUT)
}

/// Starts a program with a window of its own and leaves it alone.
pub fn open(name: &str, args: &[&str]) -> bool {
    let Some(mut command) = command(name, args) else { return false };
    match command.stdin(Stdio::null()).stdout(Stdio::null()).spawn() {
        Ok(mut child) => {
            // Somebody has to collect it when it closes, or it stays in the process list.
            std::thread::spawn(move || child.wait());
            true
        }
        Err(_) => false,
    }
}

fn command(name: &str, args: &[&str]) -> Option<Command> {
    let mut command = Command::new(find(name)?);
    command.args(args).stderr(Stdio::null());
    if let Some(app_dir) = app_dir() {
        for (key, value) in for_other_programs(std::env::vars_os(), &app_dir) {
            match value {
                Some(value) => command.env(key, value),
                None => command.env_remove(key),
            };
        }
    }
    Some(command)
}

fn finish(child: &mut Child, deadline: Instant, name: &str) -> bool {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(3)),
            _ => {
                log::warn!("{name} did not finish in time");
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// Where an AppImage has unpacked itself.
fn app_dir() -> Option<PathBuf> {
    std::env::var_os("APPDIR").filter(|dir| !dir.is_empty()).map(PathBuf::from)
}

/// An AppImage points library and theme paths into itself. Programs of the system crash or look
/// broken with those, so they get the variables without our parts. Returns only what changes.
fn for_other_programs(
    vars: impl Iterator<Item = (OsString, OsString)>,
    app_dir: &Path,
) -> Vec<(OsString, Option<OsString>)> {
    vars.filter_map(|(key, value)| {
        if key == "GDK_BACKEND" {
            return Some((key, None));
        }
        let all: Vec<PathBuf> = std::env::split_paths(&value).collect();
        let kept: Vec<&PathBuf> = all.iter().filter(|part| !part.starts_with(app_dir)).collect();
        if kept.len() == all.len() {
            return None;
        }
        let rest = std::env::join_paths(kept).ok().filter(|rest| !rest.is_empty());
        Some((key, rest))
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_hangs_is_stopped() {
        let started = Instant::now();
        assert_eq!(read("sleep", &["20"], Duration::from_millis(100)), None);
        assert!(!feed("sleep", &["20"], b"text", Duration::from_millis(100)));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn long_text_goes_in_and_comes_out() {
        // Longer than a pipe holds, so writing has to go on while the program runs.
        let text = "ab".repeat(200_000);
        assert!(feed("grep", &["-q", "abab"], text.as_bytes(), TIMEOUT));
        assert!(!feed("false", &[], b"", TIMEOUT));
        assert_eq!(read("printf", &["one two"], TIMEOUT).as_deref(), Some(&b"one two"[..]));
        assert!(read("talx-no-such-program", &[], TIMEOUT).is_none());
    }

    #[test]
    fn other_programs_do_not_see_the_appimage() {
        let vars = [
            ("LD_LIBRARY_PATH", "/tmp/.mount_talx/usr/lib"),
            ("XDG_DATA_DIRS", "/tmp/.mount_talx/usr/share:/usr/local/share:/usr/share"),
            ("GDK_BACKEND", "x11"),
            ("HOME", "/home/sam"),
        ];
        let vars = vars.into_iter().map(|(k, v)| (k.into(), v.into()));
        let changed = for_other_programs(vars, Path::new("/tmp/.mount_talx"));
        assert_eq!(
            changed,
            [
                ("LD_LIBRARY_PATH".into(), None),
                ("XDG_DATA_DIRS".into(), Some("/usr/local/share:/usr/share".into())),
                ("GDK_BACKEND".into(), None),
            ]
        );
    }

    #[test]
    fn programs_inside_the_appimage_are_not_the_users() {
        assert!(find_in("sh", OsStr::new("/nowhere:/bin"), None).is_some());
        assert!(find_in("sh", OsStr::new("/bin"), Some(Path::new("/bin"))).is_none());
    }
}
