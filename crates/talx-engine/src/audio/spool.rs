//! Writes a recording to disk while it is still running.

use crate::RATE;
use std::fs::File;
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const HEADER: u32 = 44;
/// The most a killed process can lose.
const WRITE_EVERY: Duration = Duration::from_millis(500);
/// How often the system is asked to put it on the disk for real, against a power cut.
const SYNC_EVERY: Duration = Duration::from_secs(5);

pub fn write_wav(path: &Path, samples: &[f32]) -> io::Result<()> {
    let mut wav = Wav::create(path)?;
    for part in samples.chunks(RATE as usize * 10) {
        wav.append(&to_pcm(part))?;
    }
    wav.seal()?;
    wav.file.sync_all()
}

fn to_pcm(samples: &[f32]) -> Vec<u8> {
    samples.iter().flat_map(|sample| ((sample * 32_767.0) as i16).to_le_bytes()).collect()
}

/// A 16-bit mono WAV that can be read at every moment: sound first, then the header that counts
/// it. A failed write leaves everything before it intact and can be tried again.
struct Wav {
    file: File,
    written: u32,
}

impl Wav {
    fn create(path: &Path) -> io::Result<Self> {
        let mut file = File::create(path)?;
        let mut header = Vec::with_capacity(HEADER as usize);
        header.extend(b"RIFF\x24\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0");
        header.extend(RATE.to_le_bytes());
        header.extend((RATE * 2).to_le_bytes());
        header.extend(b"\x02\0\x10\0data\0\0\0\0");
        file.write_all(&header)?;
        Ok(Self { file, written: 0 })
    }

    fn append(&mut self, pcm: &[u8]) -> io::Result<()> {
        self.file.seek(SeekFrom::Start(u64::from(HEADER) + u64::from(self.written)))?;
        self.file.write_all(pcm)?;
        self.written = self.written.saturating_add(pcm.len() as u32);
        Ok(())
    }

    fn seal(&mut self) -> io::Result<()> {
        self.file.seek(SeekFrom::Start(4))?;
        self.file.write_all(&self.written.saturating_add(HEADER - 8).to_le_bytes())?;
        self.file.seek(SeekFrom::Start(40))?;
        self.file.write_all(&self.written.to_le_bytes())
    }
}

/// The file of a running recording, on a thread of its own so a slow disk never holds up sound.
pub(super) struct Spool {
    path: PathBuf,
    samples: Sender<Arc<Vec<f32>>>,
    thread: JoinHandle<bool>,
}

impl Spool {
    /// `on_trouble` is called once, the first time something cannot be written.
    pub fn start(path: &Path, on_trouble: impl FnOnce(io::Error) + Send + 'static) -> io::Result<Self> {
        let (samples, incoming) = channel();
        let target = path.to_path_buf();
        let thread = std::thread::Builder::new()
            .name("talx-spool".into())
            .spawn(move || run(&target, &incoming, on_trouble))?;
        Ok(Self { path: path.to_path_buf(), samples, thread })
    }

    pub fn write(&self, samples: Arc<Vec<f32>>) {
        // Only fails when the thread is gone, which `finish` reports.
        let _ = self.samples.send(samples);
    }

    /// The path, if all of the recording is in it.
    pub fn finish(self) -> Option<PathBuf> {
        drop(self.samples);
        self.thread.join().unwrap_or(false).then_some(self.path)
    }
}

fn run(path: &Path, incoming: &Receiver<Arc<Vec<f32>>>, on_trouble: impl FnOnce(io::Error)) -> bool {
    let mut on_trouble = Some(on_trouble);
    let mut wav = None;
    // What is not in the file yet. Keeps growing while the disk is full, and is tried again.
    let mut waiting = Vec::new();
    let mut last_write = Instant::now();
    let mut last_sync = Instant::now();
    loop {
        let ended = match incoming.recv_timeout(WRITE_EVERY) {
            Ok(samples) => {
                waiting.extend(to_pcm(&samples));
                false
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => true,
        };
        if !ended && wav.is_some() && last_write.elapsed() < WRITE_EVERY {
            continue;
        }
        last_write = Instant::now();
        let sync = ended || last_sync.elapsed() >= SYNC_EVERY;
        if sync {
            last_sync = Instant::now();
        }
        match write(path, &mut wav, &mut waiting, sync) {
            Ok(()) if ended => return true,
            Ok(()) => {}
            Err(error) => {
                log::warn!("cannot write the recording: {:?}", error.kind());
                if let Some(report) = on_trouble.take() {
                    report(error);
                }
                if ended {
                    return false;
                }
            }
        }
    }
}

fn write(path: &Path, wav: &mut Option<Wav>, waiting: &mut Vec<u8>, sync: bool) -> io::Result<()> {
    let wav = match wav {
        Some(wav) => wav,
        None => wav.insert(Wav::create(path)?),
    };
    if !waiting.is_empty() {
        wav.append(waiting)?;
        waiting.clear();
        wav.seal()?;
    }
    if sync {
        wav.file.sync_data()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::read_file;

    fn tone(count: usize) -> Vec<f32> {
        (0..count).map(|i| 0.5 * (i as f32 * 0.1).sin()).collect()
    }

    #[test]
    fn the_file_is_whole_while_recording_and_after() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.wav");
        let spool = Spool::start(&path, |error| panic!("{error}")).unwrap();
        let sound = tone(16_000);
        spool.write(Arc::new(sound.clone()));
        std::thread::sleep(WRITE_EVERY * 3);

        // What another program would find if this one were killed now.
        let killed = folder.path().join("killed.wav");
        std::fs::copy(&path, &killed).unwrap();
        assert_eq!(read_file(&killed).unwrap().len(), 16_000);

        spool.write(Arc::new(sound));
        assert_eq!(spool.finish().as_deref(), Some(path.as_path()));
        let read = read_file(&path).unwrap();
        assert_eq!(read.len(), 32_000);
        assert!((read[1234] - tone(2000)[1234]).abs() < 0.001);
    }

    #[test]
    fn a_disk_that_works_again_gets_the_whole_recording() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("missing").join("a.wav");
        let (reported, trouble) = channel();
        let spool = Spool::start(&path, move |error| reported.send(error.kind()).unwrap()).unwrap();
        spool.write(Arc::new(tone(16_000)));
        trouble.recv_timeout(Duration::from_secs(5)).unwrap();
        std::fs::create_dir(folder.path().join("missing")).unwrap();
        spool.write(Arc::new(tone(16_000)));
        assert!(spool.finish().is_some());
        assert_eq!(read_file(&path).unwrap().len(), 32_000);
    }

    #[test]
    fn loud_sound_does_not_wrap_around() {
        assert_eq!(to_pcm(&[2.0, -2.0]), [0xff, 0x7f, 0x00, 0x80]);
    }
}
