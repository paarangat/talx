//! Starts the engine process, talks to it, and replaces it when it crashes.

use super::protocol::{encode, json_length, Answer, Ask, Fault, Hear, Words, HELLO};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::time::timeout;

const HELLO_WITHIN: Duration = Duration::from_secs(30);
/// How much a program may print before its hello.
const MOST_NOISE: usize = 64 * 1024;
/// Loading from a slow disk, and preparing the graphics card the first time.
const LOAD_WITHIN: Duration = Duration::from_secs(120);
/// A computer that needs longer than this per second of sound is stuck, not slow.
const SLOWEST: u32 = 20;
const END_WITHIN: Duration = Duration::from_secs(2);

/// Which program to run as the engine.
#[derive(Clone, Default)]
pub(super) struct Launch {
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub environment: Vec<(String, String)>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Trouble {
    Fault(Fault),
    /// Twice in a row.
    Crashed,
    Stuck,
}

/// At most one engine process, started when it is needed.
pub(super) struct Process {
    launch: Launch,
    worker: Option<Worker>,
    /// Set after a crash: from then on without the graphics card, the likeliest culprit.
    careful: bool,
}

struct Worker {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    asked: u64,
}

impl Process {
    pub fn new(launch: Launch) -> Self {
        Self { launch, worker: None, careful: false }
    }

    /// `hear` of `None` only loads the model. A crash is answered with one new process and one
    /// more try. Must run to its end once begun, or the two sides get out of step.
    pub async fn ask(&mut self, model: &Path, hear: Option<Hear>, samples: &[f32]) -> Result<Words, Trouble> {
        let limit =
            LOAD_WITHIN + SLOWEST * Duration::from_secs(samples.len() as u64 / u64::from(crate::RATE));
        for _ in 0..2 {
            match timeout(limit, self.try_ask(model, &hear, samples)).await {
                Ok(Ok(answer)) => return answer.result.map_err(Trouble::Fault),
                Ok(Err(error)) => {
                    log::warn!("the engine process stopped: {:?}", error.kind());
                    self.kill();
                    self.careful = true;
                }
                Err(_) => {
                    log::warn!("the engine process does not answer");
                    self.kill();
                    return Err(Trouble::Stuck);
                }
            }
        }
        Err(Trouble::Crashed)
    }

    async fn try_ask(&mut self, model: &Path, hear: &Option<Hear>, samples: &[f32]) -> io::Result<Answer> {
        let worker = match &mut self.worker {
            Some(worker) => worker,
            None => self.worker.insert(Worker::start(&self.launch).await?),
        };
        worker
            .ask(
                Ask { id: 0, model: model.to_path_buf(), careful: self.careful, hear: hear.clone() },
                samples,
            )
            .await
    }

    /// Lets the process end by itself, which frees its memory.
    pub async fn end(&mut self) {
        let Some(Worker { mut child, stdin, .. }) = self.worker.take() else {
            return;
        };
        // The process ends when nobody can ask it anything any more.
        drop(stdin);
        if timeout(END_WITHIN, child.wait()).await.is_err() {
            let _ = child.kill().await;
        }
    }

    /// At once, whatever it is doing.
    pub fn kill(&mut self) {
        // Dropping the child kills it, and tokio collects it afterwards.
        self.worker = None;
    }

    #[cfg(test)]
    pub fn process_id(&self) -> Option<u32> {
        self.worker.as_ref().and_then(|worker| worker.child.id())
    }
}

impl Worker {
    async fn start(launch: &Launch) -> io::Result<Self> {
        let mut command = Command::new(&launch.program);
        command.args(&launch.arguments).envs(launch.environment.iter().cloned());
        // What the engine prints may contain what was said, so it goes nowhere.
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let mut child = command.spawn()?;
        let gone = || io::Error::from(ErrorKind::BrokenPipe);
        let stdin = child.stdin.take().ok_or_else(gone)?;
        let stdout = BufReader::new(child.stdout.take().ok_or_else(gone)?);
        let mut worker = Self { child, stdin, stdout, asked: 0 };
        timeout(HELLO_WITHIN, worker.wait_for_hello())
            .await
            .map_err(|_| io::Error::from(ErrorKind::TimedOut))??;
        Ok(worker)
    }

    async fn wait_for_hello(&mut self) -> io::Result<()> {
        let mut seen = Vec::new();
        while !seen.ends_with(HELLO) {
            if seen.len() > MOST_NOISE {
                return Err(io::Error::new(ErrorKind::InvalidData, "not an engine process"));
            }
            seen.push(self.stdout.read_u8().await?);
        }
        Ok(())
    }

    async fn ask(&mut self, mut ask: Ask, samples: &[f32]) -> io::Result<Answer> {
        self.asked += 1;
        ask.id = self.asked;
        self.stdin.write_all(&encode(&ask, samples)?).await?;
        self.stdin.flush().await?;
        let mut size = [0; 4];
        self.stdout.read_exact(&mut size).await?;
        let mut json = vec![0; json_length(size)?];
        self.stdout.read_exact(&mut json).await?;
        let answer: Answer = serde_json::from_slice(&json)?;
        if answer.id != ask.id {
            return Err(io::Error::new(ErrorKind::InvalidData, "answer to another question"));
        }
        Ok(answer)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::worker::{serve, Ears};
    use super::*;

    const FLAG: &str = "TALX_FAKE_ENGINE";

    /// This test binary, running [`fake_engine`] and nothing else.
    pub fn fake_launch() -> Launch {
        let this = "local::process::tests::fake_engine";
        Launch {
            program: std::env::current_exe().unwrap(),
            arguments: ["--exact", this, "--ignored", "--nocapture"].map(String::from).to_vec(),
            environment: vec![(FLAG.into(), "1".into())],
        }
    }

    struct FakeEars;

    impl Ears for FakeEars {
        /// The model's file name says how to misbehave.
        fn load(&mut self, model: &Path, careful: bool) -> Result<(), Fault> {
            match model.file_name().and_then(|name| name.to_str()) {
                Some("broken") => Err(Fault::BrokenModel),
                Some("crashes") => std::process::abort(),
                Some("crashes-once") if !careful => std::process::abort(),
                _ => Ok(()),
            }
        }

        fn hear(&mut self, samples: &[f32], how: &Hear) -> Result<(String, Option<String>), Fault> {
            println!("a library that prints");
            Ok((format!("{} samples, {}", samples.len(), how.vocabulary.join(" ")), how.language.clone()))
        }
    }

    #[test]
    #[ignore = "started by the other tests as their engine process"]
    fn fake_engine() {
        if std::env::var_os(FLAG).is_some() {
            serve(&mut FakeEars).unwrap();
        }
    }

    fn hear() -> Option<Hear> {
        Some(Hear { language: Some("en".into()), vocabulary: vec!["Talx".into()] })
    }

    #[tokio::test]
    async fn answers_and_ends_when_told() {
        let mut process = Process::new(fake_launch());
        process.ask(Path::new("good"), None, &[]).await.unwrap();
        let first = process.process_id().unwrap();
        for count in [0, 5, 400_000] {
            let words = process.ask(Path::new("good"), hear(), &vec![0.5; count]).await.unwrap();
            assert_eq!(words.text, format!("{count} samples, Talx"));
            assert_eq!(words.language.as_deref(), Some("en"));
        }
        assert_eq!(process.process_id(), Some(first), "one process for all of them");
        process.end().await;
        assert!(!Path::new(&format!("/proc/{first}")).exists(), "no zombie is left");
        assert!(process.ask(Path::new("good"), hear(), &[]).await.is_ok(), "starts again when needed");
    }

    #[tokio::test]
    async fn one_crash_goes_unnoticed_and_two_are_reported() {
        let mut process = Process::new(fake_launch());
        assert_eq!(
            process.ask(Path::new("crashes-once"), hear(), &[0.0; 9]).await.unwrap().text,
            "9 samples, Talx"
        );
        assert_eq!(process.ask(Path::new("crashes"), hear(), &[0.0; 9]).await, Err(Trouble::Crashed));
        assert_eq!(
            process.ask(Path::new("broken"), hear(), &[0.0; 9]).await,
            Err(Trouble::Fault(Fault::BrokenModel))
        );
        assert!(process.ask(Path::new("good"), hear(), &[0.0; 9]).await.is_ok());
    }

    #[tokio::test]
    async fn the_engine_does_not_outlive_the_app() {
        let mut process = Process::new(fake_launch());
        process.ask(Path::new("good"), None, &[]).await.unwrap();
        let mut worker = process.worker.take().unwrap();
        // What the engine sees when the app is killed: the other end of the pipe is gone.
        drop(worker.stdin);
        assert!(timeout(Duration::from_secs(5), worker.child.wait()).await.is_ok());
    }

    #[tokio::test]
    async fn the_wrong_program_is_not_mistaken_for_an_engine() {
        let mut process = Process::new(Launch {
            program: "/bin/echo".into(),
            arguments: vec!["hi".into()],
            ..Default::default()
        });
        assert_eq!(process.ask(Path::new("good"), None, &[]).await, Err(Trouble::Crashed));
    }
}
