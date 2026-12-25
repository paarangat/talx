//! The log file people can attach to a bug report. It never holds what somebody said: our own
//! code logs only what happened, other crates are heard only when something is wrong, and a panic
//! is noted by its place, because its message can quote the text being worked on.

use log::{Level, LevelFilter, Log, Metadata, Record};
use parking_lot::Mutex;
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

/// One full file is kept next to the current one.
const LARGEST: u64 = 1_000_000;

struct LogFile {
    path: PathBuf,
    open: Mutex<Option<(File, u64)>>,
}

/// Starts logging into `dir/talx.log`. Without a writable folder Talx runs on without a log.
pub fn start(dir: &Path) {
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let log = LogFile { path: dir.join("talx.log"), open: Mutex::new(None) };
    if log::set_boxed_logger(Box::new(log)).is_ok() {
        log::set_max_level(LevelFilter::Info);
    }
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let thread = std::thread::current();
        log::error!("panic at {place} in thread {}", thread.name().unwrap_or("without a name"));
        #[cfg(debug_assertions)]
        eprintln!("{info}");
    }));
    log::info!("Talx {} on {}", env!("CARGO_PKG_VERSION"), talx_platform::system_name());
}

impl Log for LogFile {
    fn enabled(&self, metadata: &Metadata) -> bool {
        // PulseAudio reports every ordinary goodbye as an error, and we ask it for microphones often.
        let chatter = metadata.target().starts_with("pulseaudio");
        let least = if metadata.target().starts_with("talx") { Level::Info } else { Level::Warn };
        metadata.level() <= least && !chatter
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let time = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let line = format!("{time} {:5} {}: {}\n", record.level(), record.target(), record.args());
        #[cfg(debug_assertions)]
        eprint!("{line}");
        self.write(&line);
    }

    fn flush(&self) {}
}

impl LogFile {
    fn write(&self, line: &str) {
        let mut open = self.open.lock();
        if open.as_ref().is_some_and(|(_, size)| *size > LARGEST) {
            *open = None;
            let _ = fs::rename(&self.path, self.path.with_extension("old.log"));
        }
        if open.is_none() {
            let Ok(file) = OpenOptions::new().create(true).append(true).open(&self.path) else {
                return;
            };
            let size = file.metadata().map(|m| m.len()).unwrap_or(0);
            *open = Some((file, size));
        }
        if let Some((file, size)) = open.as_mut() {
            let _ = file.write_all(line.as_bytes());
            *size += line.len() as u64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_a_new_file_when_the_old_one_is_full() {
        let dir = std::env::temp_dir().join(format!("talx-log-{}", talx_core::new_id()));
        fs::create_dir_all(&dir).unwrap();
        let log = LogFile { path: dir.join("talx.log"), open: Mutex::new(None) };
        log.write(&"x".repeat(LARGEST as usize + 1));
        log.write("second\n");
        assert_eq!(fs::read_to_string(dir.join("talx.log")).unwrap(), "second\n");
        assert_eq!(fs::metadata(dir.join("talx.old.log")).unwrap().len(), LARGEST + 1);
        fs::remove_dir_all(&dir).unwrap();
    }
}
