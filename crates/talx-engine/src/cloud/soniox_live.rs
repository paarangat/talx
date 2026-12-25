//! Words while you speak. One WebSocket per dictation: sound goes out as it is recorded, tokens
//! come back. A token is either final, or will be replaced by the next answer.

use super::soniox::{hints, Spoken};
use super::{languages, CloudRequest, LiveCloud};
use crate::providers::{facts, Account};
use crate::{http, problem, Result, Transcript};
use futures_util::{SinkExt, StreamExt};
use reqwest::{Method, StatusCode, Upgraded};
use serde_json::{json, Value};
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use talx_core::{LiveWords, Problem, ProblemKind, ProviderId};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::handshake::{client::generate_key, derive_accept_key};
use tokio_tungstenite::tungstenite::{protocol::Role, Message};
use tokio_tungstenite::WebSocketStream;

const CONNECT: Duration = Duration::from_secs(8);
/// Time for the last words after you stop.
const LAST_WORDS: Duration = Duration::from_secs(10);
/// Soniox hangs up after 20 quiet seconds.
const PING: Duration = Duration::from_secs(5);
/// 4 seconds of sound, well below the largest message Soniox takes.
const CHUNK: usize = 64_000;

pub(super) struct Live {
    /// Gone once you stopped speaking.
    sound: Option<mpsc::UnboundedSender<Vec<u8>>>,
    listening: JoinHandle<Result<Transcript>>,
    failed: Option<Problem>,
}

type Words = Arc<dyn Fn(LiveWords) + Send + Sync>;

impl Live {
    pub fn start(
        account: impl Future<Output = Result<Account>> + Send + 'static,
        request: &CloudRequest<'_>,
        on_words: Words,
    ) -> Self {
        let mut start = hints(request);
        start.insert(
            "model".into(),
            if request.model.is_empty() {
                facts(ProviderId::Soniox).speech_model
            } else {
                request.model
            }
            .into(),
        );
        start.insert("audio_format".into(), "pcm_s16le".into());
        start.insert("sample_rate".into(), crate::RATE.into());
        start.insert("num_channels".into(), 1.into());
        let start = Value::Object(start).to_string();
        let chosen = languages::only_one(request.languages);
        let (sound, incoming) = mpsc::unbounded_channel();
        let listening = tokio::spawn(async move {
            let account = account.await?;
            let mut heard = follow(&account, start, incoming, on_words).await?;
            heard.language = heard
                .language
                .and_then(|said| languages::heard(&said))
                .or(chosen)
                .filter(|_| !heard.text.is_empty());
            Ok(heard)
        });
        Self {
            sound: Some(sound),
            listening,
            failed: None,
        }
    }

    /// Waits for the listening task, which has ended or is about to.
    async fn result(&mut self) -> Result<Transcript> {
        if let Some(problem) = &self.failed {
            return Err(problem.clone());
        }
        let result = (&mut self.listening).await.unwrap_or_else(|_| Err(lost()));
        self.failed = result.as_ref().err().cloned();
        result
    }
}

#[async_trait::async_trait]
impl LiveCloud for Live {
    async fn push(&mut self, samples: &[f32]) -> Result<()> {
        for chunk in samples.chunks(CHUNK) {
            let bytes = chunk
                .iter()
                .flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes())
                .collect();
            if self
                .sound
                .as_ref()
                .is_none_or(|sound| sound.send(bytes).is_err())
            {
                // Nobody is listening any more, so the reason is there.
                return self.result().await.and(Err(lost()));
            }
        }
        Ok(())
    }

    async fn finish(mut self: Box<Self>) -> Result<Transcript> {
        self.sound = None;
        self.result().await
    }
}

impl Drop for Live {
    /// Cancelling a dictation closes the connection at once.
    fn drop(&mut self) {
        self.listening.abort();
    }
}

fn lost() -> Problem {
    problem(
        ProblemKind::Offline,
        "The connection to Soniox was lost. Check your internet connection and try again.",
    )
}

async fn follow(
    account: &Account,
    start: String,
    mut sound: mpsc::UnboundedReceiver<Vec<u8>>,
    on_words: Words,
) -> Result<Transcript> {
    let mut socket = tokio::time::timeout(CONNECT, connect(account))
        .await
        .unwrap_or_else(|_| Err(http::too_slow(account.name)))?;
    socket
        .send(Message::text(start))
        .await
        .map_err(|_| lost())?;

    let mut heard = Heard::default();
    let mut speaking = true;
    let mut ping = tokio::time::interval(PING);
    let last_words = tokio::time::sleep(LAST_WORDS);
    tokio::pin!(last_words);
    loop {
        tokio::select! {
            chunk = sound.recv(), if speaking => {
                let message = match chunk {
                    Some(bytes) => Message::binary(bytes),
                    None => {
                        speaking = false;
                        last_words.as_mut().reset(tokio::time::Instant::now() + LAST_WORDS);
                        // An empty message ends the recording and settles every word.
                        Message::text("")
                    }
                };
                // When sending fails, the reason may still be waiting to be read.
                if socket.send(message).await.is_err() {
                    speaking = false;
                    last_words.as_mut().reset(tokio::time::Instant::now() + Duration::from_secs(1));
                }
            }
            answer = socket.next() => match answer {
                Some(Ok(Message::Text(text))) => {
                    let answer: Value = serde_json::from_str(&text).map_err(|_| http::unreadable(account.name))?;
                    if let Some(code) = answer["error_code"].as_u64() {
                        log::warn!("Soniox stopped with {code}");
                        return Err(http::explain(account.name, code as u16, &text));
                    }
                    if heard.take(&answer) {
                        on_words(heard.words());
                    }
                    if answer["finished"] == true {
                        return Ok(heard.transcript());
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => return Err(lost()),
                Some(Ok(_)) => {}
            },
            _ = ping.tick(), if speaking => {
                // A broken connection shows up when reading.
                let _ = socket.send(Message::text(json!({ "type": "ping", "id": 1 }).to_string())).await;
            }
            () = &mut last_words, if !speaking => return Err(http::too_slow(account.name)),
        }
    }
}

/// Goes through the shared client, so that proxies and certificates work the same everywhere.
async fn connect(account: &Account) -> Result<WebSocketStream<Upgraded>> {
    let key = generate_key();
    let request = account
        .request(
            Method::GET,
            &format!("{}/transcribe-websocket", account.second),
        )?
        .header("connection", "Upgrade")
        .header("upgrade", "websocket")
        .header("sec-websocket-version", "13")
        .header("sec-websocket-key", &key);
    let response = request
        .send()
        .await
        .map_err(|error| http::broken(account.name, &error))?;
    let status = response.status();
    if status != StatusCode::SWITCHING_PROTOCOLS {
        return Err(http::explain(
            account.name,
            status.as_u16(),
            &response.text().await.unwrap_or_default(),
        ));
    }
    if response
        .headers()
        .get("sec-websocket-accept")
        .is_none_or(|accept| accept.as_bytes() != derive_accept_key(key.as_bytes()).as_bytes())
    {
        return Err(http::unreadable(account.name));
    }
    let stream = response.upgrade().await.map_err(|_| lost())?;
    Ok(WebSocketStream::from_raw_socket(stream, Role::Client, None).await)
}

#[derive(Default)]
struct Heard {
    settled: String,
    moving: String,
    spoken: Spoken,
}

impl Heard {
    /// Returns whether the words changed.
    fn take(&mut self, answer: &Value) -> bool {
        let before = (self.settled.len(), std::mem::take(&mut self.moving));
        for token in answer["tokens"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
        {
            if matches!(token["text"].as_str(), Some("<fin>" | "<end>")) {
                continue;
            }
            if token["is_final"] == true {
                self.settled.push_str(self.spoken.add(token));
            } else {
                self.moving
                    .push_str(token["text"].as_str().unwrap_or_default());
            }
        }
        (self.settled.len(), &self.moving) != (before.0, &before.1)
    }

    fn words(&self) -> LiveWords {
        let settled = self.settled.trim_start().to_owned();
        let moving = if settled.is_empty() {
            self.moving.trim_start()
        } else {
            &self.moving
        };
        LiveWords {
            moving: moving.to_owned(),
            settled,
        }
    }

    fn transcript(self) -> Transcript {
        let text = format!("{}{}", self.settled, self.moving).trim().to_owned();
        Transcript {
            text,
            language: self.spoken.most(),
            engine: facts(ProviderId::Soniox).engine.to_owned(),
        }
    }
}
