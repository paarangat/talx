use super::*;
use crate::http::test_server::{Reply, Seen, Server};
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::time::Duration;
use talx_core::{LiveWords, Problem};
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::Message;
use ProviderId::*;

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|text| text.to_string()).collect()
}

/// One second of a quiet tone, sent to a provider that answers as told.
async fn ask(
    provider: ProviderId,
    languages: &[&str],
    replies: Vec<Reply>,
) -> (Result<Transcript>, Vec<Seen>) {
    let server = Server::start(replies).await;
    let (languages, vocabulary) = (strings(languages), strings(&["Talx", "Ada Lovelace"]));
    let request = CloudRequest {
        provider,
        model: "",
        languages: &languages,
        vocabulary: &vocabulary,
    };
    let samples = (0..RATE).map(|i| (i as f32 * 0.1).sin() * 0.1).collect();
    let transcript = listen(
        &Account::for_test(provider, server.url("")),
        Arc::new(samples),
        &request,
    )
    .await;
    (transcript, server.seen())
}

fn assert_flac(bytes: &[u8]) {
    let mut reader = claxon::FlacReader::new(bytes).unwrap();
    assert_eq!(
        (reader.streaminfo().sample_rate, reader.samples().count()),
        (16_000, 16_000)
    );
}

/// All fields of an upload form except the sound, which must be a FLAC file.
fn fields(seen: &Seen, sound: &str) -> Vec<(String, String)> {
    let mut form = seen.form();
    let at = form.iter().position(|(name, ..)| name == sound).unwrap();
    let (_, head, bytes) = form.remove(at);
    assert!(
        head.contains("audio/flac") && head.contains("filename="),
        "{head}"
    );
    assert_flac(&bytes);
    form.into_iter()
        .map(|(name, _, bytes)| (name, String::from_utf8(bytes).unwrap()))
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

#[track_caller]
fn assert_heard(transcript: Result<Transcript>, language: Option<&str>, engine: &str) {
    let transcript = transcript.unwrap();
    assert_eq!(
        (
            transcript.text.as_str(),
            transcript.language.as_deref(),
            transcript.engine.as_str()
        ),
        ("Hello there.", language, engine)
    );
}

#[tokio::test]
async fn groq() {
    let (heard, seen) = ask(
        Groq,
        &["en"],
        vec![Reply::json(
            200,
            r#"{"text":" Hello there.","language":"English"}"#,
        )],
    )
    .await;
    assert_heard(heard, Some("en"), "Groq Whisper");
    assert_eq!(
        (
            seen[0].path.as_str(),
            seen[0].headers["authorization"].as_str()
        ),
        ("/audio/transcriptions", "Bearer not-a-real-key")
    );
    let expected = [
        ("model", "whisper-large-v3-turbo"),
        ("response_format", "verbose_json"),
        ("language", "en"),
        ("prompt", "Talx, Ada Lovelace."),
    ];
    assert_eq!(fields(&seen[0], "file"), pairs(&expected));

    // Whisper takes one language. With several, it has to find out by itself.
    let (heard, seen) = ask(
        Groq,
        &["en", "de"],
        vec![Reply::json(
            200,
            r#"{"text":"Hello there.","language":"german"}"#,
        )],
    )
    .await;
    assert_heard(heard, Some("de"), "Groq Whisper");
    assert!(seen[0].values("language").is_empty());
}

#[tokio::test]
async fn openai() {
    let (heard, seen) = ask(
        Openai,
        &["en", "de"],
        vec![Reply::json(
            200,
            r#"{"text":"Hello there.","languages":[{"code":"en"}]}"#,
        )],
    )
    .await;
    assert_heard(heard, Some("en"), "OpenAI Transcribe");
    let expected = [
        ("model", "gpt-transcribe"),
        ("response_format", "json"),
        ("languages[]", "en"),
        ("languages[]", "de"),
        ("keywords[]", "Talx"),
        ("keywords[]", "Ada Lovelace"),
    ];
    assert_eq!(fields(&seen[0], "file"), pairs(&expected));
}

#[tokio::test]
async fn openrouter() {
    let (heard, seen) = ask(
        Openrouter,
        &["en"],
        vec![Reply::json(200, r#"{"text":"Hello there."}"#)],
    )
    .await;
    assert_heard(heard, Some("en"), "OpenRouter");
    let expected = [
        ("model", "openai/whisper-large-v3-turbo"),
        ("language", "en"),
        ("prompt", "Talx, Ada Lovelace."),
    ];
    assert_eq!(fields(&seen[0], "file"), pairs(&expected));
}

#[tokio::test]
async fn mistral() {
    let (heard, seen) = ask(
        Mistral,
        &[],
        vec![Reply::json(
            200,
            r#"{"text":"Hello there.","language":"en"}"#,
        )],
    )
    .await;
    assert_heard(heard, Some("en"), "Mistral Voxtral");
    let expected = [
        ("model", "voxtral-mini-transcribe-3-1"),
        ("return_language", "true"),
        ("context_bias", "Talx"),
        ("context_bias", "Ada Lovelace"),
    ];
    assert_eq!(fields(&seen[0], "file"), pairs(&expected));
    let (_, seen) = ask(
        Mistral,
        &["en"],
        vec![Reply::json(200, r#"{"text":"Hello there."}"#)],
    )
    .await;
    assert_eq!(
        (
            seen[0].values("language"),
            seen[0].values("return_language")
        ),
        (strings(&["en"]), vec![])
    );
}

#[tokio::test]
async fn deepgram() {
    let reply = r#"{"results":{"channels":[{"alternatives":[{"transcript":"Hello there.","languages":["en"]}]}]}}"#;
    let (heard, seen) = ask(Deepgram, &["en"], vec![Reply::json(200, reply)]).await;
    assert_heard(heard, Some("en"), "Deepgram Nova");
    assert_eq!(
        seen[0].path,
        "/listen?model=nova-3&smart_format=true&language=en&keyterm=Talx&keyterm=Ada+Lovelace"
    );
    assert_eq!(
        (
            seen[0].headers["authorization"].as_str(),
            seen[0].headers["content-type"].as_str()
        ),
        ("Token not-a-real-key", "audio/flac")
    );
    assert_flac(&seen[0].body);
}

#[tokio::test]
async fn elevenlabs() {
    let (heard, seen) = ask(
        Elevenlabs,
        &["en", "de"],
        vec![Reply::json(
            200,
            r#"{"text":"Hello there.","language_code":"eng"}"#,
        )],
    )
    .await;
    assert_heard(heard, Some("en"), "ElevenLabs Scribe");
    assert_eq!(
        (
            seen[0].path.as_str(),
            seen[0].headers["xi-api-key"].as_str()
        ),
        ("/speech-to-text", "not-a-real-key")
    );
    let expected = [
        ("model_id", "scribe_v3"),
        ("tag_audio_events", "false"),
        ("no_verbatim", "true"),
        ("language_code", "en"),
        ("secondary_language_codes", "de"),
        ("keyterms", "Talx"),
        ("keyterms", "Ada Lovelace"),
    ];
    assert_eq!(fields(&seen[0], "file"), pairs(&expected));
}

#[tokio::test]
async fn assemblyai() {
    let (heard, seen) = ask(
        Assemblyai,
        &["en"],
        vec![Reply::json(200, r#"{"text":"Hello there."}"#)],
    )
    .await;
    assert_heard(heard, Some("en"), "AssemblyAI");
    assert_eq!(
        (
            seen[0].path.as_str(),
            seen[0].headers["authorization"].as_str()
        ),
        ("/transcribe", "not-a-real-key")
    );
    assert_eq!(seen[0].headers["x-aai-model"], "universal-3-6-pro");
    assert_eq!(
        seen[0].form()[0].0,
        "config",
        "the settings have to come first"
    );
    let config: Value = serde_json::from_str(&fields(&seen[0], "audio")[0].1).unwrap();
    assert_eq!(
        config,
        json!({ "language_codes": ["en"], "keyterms_prompt": ["Talx", "Ada Lovelace"] })
    );
}

#[tokio::test]
async fn gemini() {
    let reply = json!({ "steps": [
        { "type": "thought", "content": [{ "type": "text", "text": "no" }] },
        { "type": "model_output", "content": [{ "type": "text", "text": "Hello there.", "annotations": [{ "language_code": "en-US" }] }] },
    ] });
    let (heard, seen) = ask(Gemini, &[], vec![Reply::json(200, reply.to_string())]).await;
    assert_heard(heard, Some("en"), "Gemini");
    assert_eq!(
        (
            seen[0].path.as_str(),
            seen[0].headers["x-goog-api-key"].as_str()
        ),
        ("/interactions", "not-a-real-key")
    );
    let body = seen[0].json();
    assert_eq!(
        (&body["model"], &body["store"]),
        (&json!("gemini-transcribe-1"), &json!(false))
    );
    let settings = json!({ "language_codes": [], "custom_vocabulary": ["Talx", "Ada Lovelace"], "mode": { "type": "verbatim" } });
    assert_eq!(body["generation_config"]["transcription_config"], settings);
    use base64::prelude::{Engine as _, BASE64_STANDARD};
    assert_flac(
        &BASE64_STANDARD
            .decode(body["input"][0]["data"].as_str().unwrap())
            .unwrap(),
    );
}

#[tokio::test]
async fn soniox_deletes_what_it_uploaded() {
    let server = Server::start(vec![
        Reply::json(201, r#"{"id":"file-1"}"#),
        Reply::json(201, r#"{"id":"job-1","status":"queued"}"#),
        Reply::json(200, r#"{"status":"processing"}"#),
        Reply::json(200, r#"{"status":"completed"}"#),
        Reply::json(
            200,
            r#"{"tokens":[{"text":"Hello","language":"en"},{"text":" there.","language":"en"}]}"#,
        ),
        Reply::json(204, ""),
        Reply::json(204, ""),
    ])
    .await;
    let (languages, vocabulary) = (strings(&["en", "de"]), strings(&["Talx"]));
    let request = CloudRequest {
        provider: Soniox,
        model: "",
        languages: &languages,
        vocabulary: &vocabulary,
    };
    let heard = listen(
        &Account::for_test(Soniox, server.url("")),
        Arc::new(vec![0.1; 16_000]),
        &request,
    )
    .await;
    assert_heard(heard, Some("en"), "Soniox");
    until(|| server.seen().len() == 7).await;
    let seen = server.seen();
    let calls: Vec<_> = seen
        .iter()
        .map(|seen| format!("{} {}", seen.method, seen.path))
        .collect();
    let (post, get, job) = (
        "POST /transcriptions",
        "GET /transcriptions/job-1",
        "/transcriptions/job-1",
    );
    assert_eq!(
        calls,
        [
            "POST /files",
            post,
            get,
            get,
            &format!("GET {job}/transcript"),
            &format!("DELETE {job}"),
            "DELETE /files/file-1"
        ]
    );
    let expected = json!({ "model": "stt-async-v6", "file_id": "file-1", "language_hints": ["en", "de"], "enable_language_identification": true, "context": { "terms": ["Talx"] } });
    assert_eq!(seen[1].json(), expected);
}

async fn until(done: impl Fn() -> bool) {
    for _ in 0..500 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("waited too long");
}

#[tokio::test]
async fn problems_are_in_plain_words_and_never_the_providers_own() {
    let body = r#"{"error":{"message":"secret raw text","code":"invalid_api_key"}}"#;
    for provider in [
        Groq, Openai, Deepgram, Elevenlabs, Assemblyai, Mistral, Gemini, Openrouter, Soniox,
    ] {
        let problem = ask(provider, &[], vec![Reply::json(401, body)])
            .await
            .0
            .unwrap_err();
        assert_eq!(problem.kind, ProblemKind::KeyRejected, "{provider:?}");
        assert!(
            problem.message.starts_with(facts(provider).name)
                && !problem.message.contains("secret"),
            "{}",
            problem.message
        );
        let strange = ask(provider, &[], vec![Reply::json(200, r#"{"surprise":1}"#)])
            .await
            .0;
        assert!(
            strange.is_err(),
            "{provider:?} must not turn a strange answer into silence"
        );
    }
}

#[test]
fn only_words_that_fit_are_sent() {
    let long = "x".repeat(51);
    let vocabulary = strings(&[
        " Talx ",
        "",
        "a <b>",
        "my address is far too long",
        &long,
        "日本語",
        "second",
    ]);
    assert_eq!(words(&vocabulary, 100, 100), ["Talx", "日本語", "second"]);
    assert_eq!(words(&vocabulary, 1, 100), ["Talx"]);
    assert_eq!(words(&vocabulary, 100, 5), ["Talx"]);
}

/// A Soniox stand-in for one connection. Sends `answers` after the first sound, and the rest
/// after the end of it, unless it hangs up first.
struct Fake {
    url: String,
    seen: Arc<Mutex<Vec<Message>>>,
    key: Arc<Mutex<String>>,
}

async fn soniox(delay: Duration, answers: Vec<Value>, last: Option<Vec<Value>>) -> Fake {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let fake = Fake {
        url,
        seen: Arc::default(),
        key: Arc::default(),
    };
    let (seen, key) = (fake.seen.clone(), fake.key.clone());
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        tokio::time::sleep(delay).await;
        #[allow(clippy::result_large_err)] // The library decides on this type.
        let look = |request: &Request, response: Response| {
            assert_eq!(request.uri().path(), "/transcribe-websocket");
            *key.lock() = request.headers()["authorization"]
                .to_str()
                .unwrap()
                .to_owned();
            Ok(response)
        };
        let mut socket = tokio_tungstenite::accept_hdr_async(stream, look)
            .await
            .unwrap();
        let mut answers = Some(answers);
        while let Some(Ok(message)) = socket.next().await {
            seen.lock().push(message.clone());
            if message.is_binary() {
                for answer in answers.take().unwrap_or_default() {
                    socket
                        .send(Message::text(answer.to_string()))
                        .await
                        .unwrap();
                }
                if last.is_none() {
                    return;
                }
            } else if message == Message::text("") {
                for answer in last.clone().unwrap_or_default() {
                    socket
                        .send(Message::text(answer.to_string()))
                        .await
                        .unwrap();
                }
            }
        }
    });
    fake
}

fn speak(fake: &Fake, languages: &[&str]) -> (Box<dyn LiveCloud>, Arc<Mutex<Vec<LiveWords>>>) {
    let words = Arc::new(Mutex::new(vec![]));
    let (languages, vocabulary) = (strings(languages), strings(&["Talx"]));
    let request = CloudRequest {
        provider: Soniox,
        model: "",
        languages: &languages,
        vocabulary: &vocabulary,
    };
    let account = Account::for_test(Soniox, fake.url.clone());
    let heard = words.clone();
    let live = soniox_live::Live::start(
        async move { Ok(account) },
        &request,
        Arc::new(move |words| heard.lock().push(words)),
    );
    (Box::new(live), words)
}

fn token(text: &str, is_final: bool) -> Value {
    json!({ "text": text, "is_final": is_final, "language": "en" })
}

fn live_words(settled: &str, moving: &str) -> LiveWords {
    LiveWords {
        settled: settled.into(),
        moving: moving.into(),
    }
}

#[tokio::test]
async fn soniox_live_revises_words_until_they_are_final() {
    let answers = vec![
        json!({ "tokens": [token("Hell", false)] }),
        json!({ "tokens": [token("Hello", true), token(" their", false)] }),
        json!({ "tokens": [] , "total_audio_proc_ms": 10 }),
        json!({ "tokens": [token(" there", false)] }),
    ];
    let last = vec![
        json!({ "tokens": [token(" there", true), token(".", true), token("<fin>", true)] }),
        json!({ "tokens": [], "finished": true }),
    ];
    // The connection is slow, so the first sound has to wait for it.
    let fake = soniox(Duration::from_millis(200), answers, Some(last)).await;
    let (mut live, words) = speak(&fake, &["en"]);
    live.push(&[0.5; 1600]).await.unwrap();
    live.push(&[-1.0; 1600]).await.unwrap();
    until(|| words.lock().len() >= 4).await;
    assert_heard(live.finish().await, Some("en"), "Soniox");

    let expected = [
        live_words("", "Hell"),
        live_words("Hello", " their"),
        live_words("Hello", ""),
        live_words("Hello", " there"),
        live_words("Hello there.", ""),
    ];
    assert_eq!(*words.lock(), expected);
    assert_eq!(*fake.key.lock(), "Bearer not-a-real-key");
    let seen = fake.seen.lock();
    let start: Value = serde_json::from_str(seen[0].to_text().unwrap()).unwrap();
    let expected = json!({
        "model": "stt-rt-v6", "audio_format": "pcm_s16le", "sample_rate": 16000, "num_channels": 1,
        "language_hints": ["en"], "enable_language_identification": true, "context": { "terms": ["Talx"] },
    });
    assert_eq!(start, expected);
    let sound: Vec<u8> = seen
        .iter()
        .filter(|message| message.is_binary())
        .flat_map(|message| message.clone().into_data())
        .collect();
    assert_eq!(
        (sound.len(), &sound[..2], &sound[6398..]),
        (
            6400,
            &16384i16.to_le_bytes()[..],
            &(-32767i16).to_le_bytes()[..]
        )
    );
}

#[tokio::test]
async fn soniox_live_reports_a_lost_connection() {
    let fake = soniox(
        Duration::ZERO,
        vec![json!({ "tokens": [token("Hello", true)] })],
        None,
    )
    .await;
    let (mut live, _) = speak(&fake, &[]);
    let mut problem: Option<Problem> = None;
    for _ in 0..500 {
        problem = live.push(&[0.1; 160]).await.err();
        if problem.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(problem.unwrap().kind, ProblemKind::Offline);
    // Asking again must neither hang nor claim success.
    assert_eq!(live.finish().await.unwrap_err().kind, ProblemKind::Offline);
}

#[tokio::test]
async fn soniox_live_explains_a_refused_key() {
    let refusal = json!({ "tokens": [], "error_code": 401, "error_type": "unauthenticated", "error_message": "raw text" });
    let fake = soniox(Duration::ZERO, vec![refusal], Some(vec![])).await;
    let (mut live, _) = speak(&fake, &[]);
    live.push(&[0.1; 160]).await.unwrap();
    let problem = live.finish().await.unwrap_err();
    assert_eq!(
        (problem.kind, problem.message.contains("raw")),
        (ProblemKind::KeyRejected, false)
    );
}
