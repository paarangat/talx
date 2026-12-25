//! Fetches one model file: continues where it stopped, checks the hash on the way, and puts the
//! file in its place only when it is right.

use super::catalog::Entry;
use super::store::cannot_write;
use crate::{problem, Result};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};
use talx_core::{Problem, ProblemKind};

const CONNECT_WITHIN: Duration = Duration::from_secs(15);
/// No bytes for this long means the connection is dead.
const SILENT_FOR: Duration = Duration::from_secs(30);
/// Tries in a row without a single new byte.
const TRIES: u32 = 4;
const REPORT_EVERY: Duration = Duration::from_millis(100);
/// Left free, so a download never fills the disk to the brim.
const SPARE: u64 = 200 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Progress {
    pub bytes: u64,
    /// Reading what is there already, or making sure of the end.
    pub checking: bool,
}

type OnProgress<'a> = dyn Fn(Progress) + Send + Sync + 'a;

enum Interruption {
    /// Worth another try.
    Connection,
    Final(Problem),
}

pub(super) async fn fetch(
    url: &str,
    entry: &Entry,
    path: &Path,
    part: &Path,
    on_progress: &OnProgress<'_>,
) -> Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| cannot_write(&error))?;
    }
    on_progress(Progress { bytes: 0, checking: true });
    let mut got = Got::so_far(part, entry.bytes).await?;
    check_space(part, entry, entry.bytes - got.bytes)?;

    let client = reqwest::Client::builder().connect_timeout(CONNECT_WITHIN).read_timeout(SILENT_FOR).build();
    let client = client.map_err(|error| {
        log::error!("no internet client: {error}");
        problem(ProblemKind::Unknown, "Talx could not start the download. Restart Talx and try again.")
    })?;
    let mut tries = 0;
    while got.bytes < entry.bytes {
        let before = got.bytes;
        match transfer(&client, url, entry, &mut got, on_progress).await {
            Ok(()) => break,
            Err(Interruption::Final(problem)) => return Err(problem),
            Err(Interruption::Connection) => {
                tries = if got.bytes > before { 1 } else { tries + 1 };
                if tries == TRIES {
                    return Err(problem(ProblemKind::Offline, "The connection was lost. Start the download again and it continues where it stopped."));
                }
                tokio::time::sleep(Duration::from_secs(1 << (tries - 1))).await;
            }
        }
    }

    on_progress(Progress { bytes: got.bytes, checking: true });
    let Got { file, hash, .. } = got;
    if hex(&hash.finalize()) != entry.sha256 {
        drop(file);
        let _ = std::fs::remove_file(part);
        return Err(problem(
            ProblemKind::ModelBroken,
            format!("{} arrived damaged. Download it again.", entry.name),
        ));
    }
    let (from, to) = (part.to_path_buf(), path.to_path_buf());
    let place = move || {
        file.sync_all()?;
        drop(file);
        std::fs::rename(from, to)
    };
    in_background(place).await.map_err(|error| cannot_write(&error))
}

/// The unfinished file and the hash of what is in it.
struct Got {
    file: File,
    hash: Sha256,
    bytes: u64,
}

impl Got {
    async fn so_far(part: &Path, expected: u64) -> Result<Self> {
        let part = part.to_path_buf();
        let read = move || {
            let mut file = OpenOptions::new().read(true).append(true).create(true).open(part)?;
            let mut hash = Sha256::new();
            let mut bytes = 0;
            let mut buffer = vec![0; 1 << 20];
            loop {
                match file.read(&mut buffer)? {
                    0 => break,
                    count => {
                        hash.update(&buffer[..count]);
                        bytes += count as u64;
                    }
                }
            }
            let mut got = Self { file, hash, bytes };
            if bytes > expected {
                got.start_over()?;
            }
            Ok(got)
        };
        in_background(read).await.map_err(|error| cannot_write(&error))
    }

    fn start_over(&mut self) -> std::io::Result<()> {
        self.file.set_len(0)?;
        self.hash = Sha256::new();
        self.bytes = 0;
        Ok(())
    }

    fn add(&mut self, chunk: &[u8]) -> std::io::Result<()> {
        self.file.write_all(chunk)?;
        self.hash.update(chunk);
        self.bytes += chunk.len() as u64;
        Ok(())
    }
}

async fn transfer(
    client: &reqwest::Client,
    url: &str,
    entry: &Entry,
    got: &mut Got,
    on_progress: &OnProgress<'_>,
) -> std::result::Result<(), Interruption> {
    let connection = |error: reqwest::Error| {
        log::warn!("model download interrupted: {}", error.without_url());
        Interruption::Connection
    };
    let disk = |error: std::io::Error| Interruption::Final(cannot_write(&error));

    let mut request = client.get(url);
    if got.bytes > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={}-", got.bytes));
    }
    let mut response = request.send().await.map_err(connection)?;
    let status = response.status();
    if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(Interruption::Connection);
    }
    if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        got.start_over().map_err(disk)?;
        return Err(Interruption::Connection);
    }
    if !status.is_success() {
        log::warn!("model download refused: {status}");
        let message = format!(
            "{} is not available for download right now. Try again later, or pick another model.",
            entry.name
        );
        return Err(Interruption::Final(problem(ProblemKind::Unknown, message)));
    }
    if got.bytes > 0 && status != reqwest::StatusCode::PARTIAL_CONTENT {
        // The server sends everything again.
        got.start_over().map_err(disk)?;
    }

    let mut reported: Option<Instant> = None;
    while let Some(chunk) = response.chunk().await.map_err(connection)? {
        if got.bytes + chunk.len() as u64 > entry.bytes {
            // Not our file. Some networks answer everything with a sign-in page.
            got.start_over().map_err(disk)?;
            let message = "The download did not return the model. If your network asks you to sign in, do that first and try again.";
            return Err(Interruption::Final(problem(ProblemKind::Offline, message)));
        }
        got.add(&chunk).map_err(disk)?;
        if reported.is_none_or(|at| at.elapsed() >= REPORT_EVERY) {
            reported = Some(Instant::now());
            on_progress(Progress { bytes: got.bytes, checking: false });
        }
    }
    if got.bytes < entry.bytes {
        return Err(Interruption::Connection);
    }
    Ok(())
}

fn check_space(part: &Path, entry: &Entry, needed: u64) -> Result<()> {
    let folder = part.parent().unwrap_or(part);
    // Without an answer from the system, trying is better than refusing.
    let free = fs4::available_space(folder).unwrap_or(u64::MAX);
    if free >= needed.saturating_add(SPARE) {
        return Ok(());
    }
    let missing = (needed + SPARE - free).div_ceil(1 << 20);
    Err(problem(
        ProblemKind::StorageFull,
        format!(
            "There is not enough space on your disk for {}. Free {missing} MB and try again.",
            entry.name
        ),
    ))
}

async fn in_background<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> std::io::Result<T> {
    tokio::task::spawn_blocking(work).await.unwrap_or_else(|_| Err(ErrorKind::Other.into()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::super::catalog::MODELS;
    use super::super::store::Store;
    use super::*;
    use parking_lot::Mutex;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::Arc;
    use talx_core::{LocalModel, ModelState};

    const SIZE: usize = 300_000;

    fn content() -> Vec<u8> {
        (0..SIZE as u32).map(|i| (i * 7 + i / 251) as u8).collect()
    }

    /// Serves [`content`] and breaks off or slows down as told. Returns its address and the
    /// `Range` headers it was asked for.
    fn server(mut break_off_after: Vec<usize>, pause: Duration) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let seen = ranges.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let head: Vec<String> =
                    lines.map_while(|line| line.ok().filter(|line| !line.is_empty())).collect();
                let range = head
                    .iter()
                    .find_map(|line| line.to_lowercase().strip_prefix("range: bytes=").map(str::to_string));
                let from: usize =
                    range.as_deref().map_or(0, |range| range.trim_end_matches('-').parse().unwrap());
                seen.lock().push(range.unwrap_or_default());
                let status = if from > 0 { "206 Partial Content" } else { "200 OK" };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    SIZE - from
                );
                let end = if break_off_after.is_empty() {
                    SIZE
                } else {
                    SIZE.min(from + break_off_after.remove(0))
                };
                for part in content()[from..end].chunks(10_000) {
                    if stream.write_all(part).is_err() {
                        break;
                    }
                    std::thread::sleep(pause);
                }
            }
        });
        (address, ranges)
    }

    struct Fixture {
        folder: tempfile::TempDir,
        store: Store,
        states: Arc<Mutex<Vec<LocalModel>>>,
    }

    fn fixture(host: String, sha256: &'static str) -> Fixture {
        let folder = tempfile::tempdir().unwrap();
        let states = Arc::new(Mutex::new(Vec::new()));
        let seen = states.clone();
        let entry = Entry { id: "tiny", file: "tiny.gguf", bytes: SIZE as u64, sha256, ..MODELS[0].clone() };
        let store = Store::new(
            folder.path().join("models"),
            host,
            vec![entry],
            Arc::new(move |model| seen.lock().push(model)),
        );
        Fixture { folder, store, states }
    }

    fn right_hash() -> &'static str {
        hex(&Sha256::digest(content())).leak()
    }

    #[tokio::test]
    async fn continues_after_a_broken_connection_and_after_a_restart() {
        let (host, ranges) = server(vec![100_000], Duration::ZERO);
        let fixture = fixture(host, right_hash());
        let models = fixture.folder.path().join("models");
        std::fs::create_dir_all(&models).unwrap();
        // Left behind by an earlier run of the app.
        std::fs::write(models.join("tiny.gguf.part"), &content()[..50_000]).unwrap();
        assert_eq!(fixture.store.models()[0].downloaded_bytes, 50_000);

        fixture.store.download("tiny").await.unwrap();
        assert_eq!(*ranges.lock(), ["50000-", "150000-"]);
        assert_eq!(std::fs::read(fixture.store.ready("tiny").unwrap()).unwrap(), content());
        assert!(!models.join("tiny.gguf.part").exists());
        assert_eq!(fixture.states.lock().last().unwrap().state, ModelState::Ready);

        fixture.store.delete("tiny").unwrap();
        assert_eq!(fixture.store.models()[0].state, ModelState::Absent);
        assert_eq!(fixture.store.ready("tiny").unwrap_err().kind, ProblemKind::ModelMissing);
    }

    #[tokio::test]
    async fn a_wrong_file_never_becomes_a_model() {
        let (host, _) = server(vec![], Duration::ZERO);
        let fixture = fixture(host, "0000");
        let problem = fixture.store.download("tiny").await.unwrap_err();
        assert_eq!(problem.kind, ProblemKind::ModelBroken);
        assert_eq!(std::fs::read_dir(fixture.folder.path().join("models")).unwrap().count(), 0);
        assert_eq!(fixture.store.models()[0].state, ModelState::Absent);
    }

    #[tokio::test]
    async fn cancelling_keeps_what_is_there_and_reports_stay_rare() {
        let (host, _) = server(vec![], Duration::from_millis(20));
        let fixture = fixture(host, right_hash());
        let begun = Instant::now();
        let cancel = async {
            while fixture.store.models()[0].downloaded_bytes < 100_000 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            fixture.store.cancel_download("tiny");
        };
        let (result, ()) = tokio::join!(fixture.store.download("tiny"), cancel);
        result.unwrap();
        let after = fixture.store.models()[0].clone();
        assert_eq!(after.state, ModelState::Absent);
        assert!((100_000..SIZE as u64).contains(&after.downloaded_bytes));
        let most = begun.elapsed().as_millis() / 100 + 4;
        assert!(fixture.states.lock().len() as u128 <= most, "{} reports", fixture.states.lock().len());

        fixture.store.download("tiny").await.unwrap();
        assert!(fixture.store.ready("tiny").is_ok());
    }
}
