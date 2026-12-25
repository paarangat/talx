use super::*;
use crate::{keys::Keys, local, vad::Vad, EngineConfig, Inner, RATE};
use parking_lot::Mutex;
use std::path::Path;
use talx_core::{Place, Settings};
use tempfile::TempDir;

/// An engine whose models answer "<number> samples, ". Speech is anything loud.
fn engine(models: &[&'static str]) -> (Engine, TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().to_path_buf();
    let config =
        EngineConfig { data_dir: path.clone(), resource_dir: path.clone(), worker_exe: path.clone() };
    let inner = Inner {
        config,
        keys: Keys::new(&path),
        local: local::tests::fake(&path, models),
        vad: Vad::new(Path::new("/nowhere")),
    };
    (Engine { inner: Arc::new(inner) }, folder)
}

fn request(model: &str) -> Request {
    let mut speech = Settings::default().speech;
    speech.place = Place::Device;
    speech.local_model = model.into();
    speech.live_words = true;
    Request { speech, vocabulary: Vec::new(), piece_after_ms: None }
}

fn sound(parts: &[(f32, bool)]) -> Vec<f32> {
    let part = |&(seconds, loud): &(f32, bool)| {
        (0..(seconds * RATE as f32) as usize)
            .map(move |i| if loud { 0.3 * (i as f32 * 0.3).sin() } else { 0.0 })
    };
    parts.iter().flat_map(part).collect()
}

/// The number of samples in each segment that was heard.
fn counts(text: &str) -> Vec<usize> {
    text.split(", ")
        .filter_map(|part| part.trim_matches([' ', ',']).strip_suffix(" samples")?.parse().ok())
        .collect()
}

async fn listen(engine: &Engine, request: Request, samples: &[f32]) -> (Result<Transcript>, Vec<Heard>) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let seen = heard.clone();
    let listener = engine.listen(request, move |event| seen.lock().push(event));
    for chunk in samples.chunks(1_600) {
        listener.push(Arc::new(chunk.to_vec()));
        tokio::task::yield_now().await;
    }
    let result = listener.finish().await;
    let heard = std::mem::take(&mut *heard.lock());
    (result, heard)
}

#[tokio::test]
async fn silence_never_reaches_an_engine() {
    let (engine, _folder) = engine(&["crashes"]);
    let silence = sound(&[(5.0, false)]);
    let (live, events) = listen(&engine, request("crashes"), &silence).await;
    assert_eq!(live.unwrap().text, "");
    assert!(matches!(events.last(), Some(Heard::Quiet { ms }) if *ms > 4_500));
    let whole = engine.transcribe(Arc::new(silence), &request("crashes"), |_| {}).await.unwrap();
    assert_eq!((whole.text.as_str(), whole.engine.as_str()), ("", "Parakeet v3"));
}

#[tokio::test]
async fn live_and_whole_hear_the_same_and_words_appear_on_the_way() {
    let (engine, _folder) = engine(&["good"]);
    let samples = sound(&[(1.0, false), (12.0, true), (1.5, false), (3.0, true), (6.0, false), (2.0, true)]);
    let (live, events) = listen(&engine, request("good"), &samples).await;
    let live = live.unwrap();
    assert_eq!(counts(&live.text).len(), 3, "{}", live.text);
    let settled = events.iter().filter_map(|event| {
        if let Heard::Words(words) = event {
            Some(counts(&words.settled).len())
        } else {
            None
        }
    });
    let settled: Vec<usize> = settled.collect();
    assert!(settled.is_sorted() && settled.last() == Some(&3), "{settled:?}");

    let progress = Mutex::new(Vec::new());
    let whole = engine
        .transcribe(Arc::new(samples), &request("good"), |done| progress.lock().push(done))
        .await
        .unwrap();
    assert_eq!(whole, live);
    let progress = progress.into_inner();
    assert!(progress.is_sorted() && progress.len() == 5 && progress[4] == 1.0, "{progress:?}");
}

#[tokio::test]
async fn keep_listening_sends_every_piece_once() {
    let (engine, _folder) = engine(&["good"]);
    let request = Request { piece_after_ms: Some(1_000), ..request("good") };
    let samples = sound(&[(2.0, true), (1.4, false), (12.0, true), (1.1, false), (1.0, false), (0.5, true)]);
    let (rest, events) = listen(&engine, request, &samples).await;
    let pieces: Vec<usize> = events
        .iter()
        .filter_map(
            |event| if let Heard::Piece(piece) = event { Some(counts(&piece.text).len()) } else { None },
        )
        .collect();
    assert_eq!(pieces, [1, 1]);
    assert_eq!(counts(&rest.unwrap().text).len(), 1, "only what came after the last piece");
}

#[tokio::test]
async fn a_failing_engine_is_a_problem_and_not_an_empty_text() {
    let (engine, _folder) = engine(&["crashes", "good"]);
    let samples = sound(&[(3.0, true), (5.0, false), (1.0, true)]);
    let (live, _) = listen(&engine, request("crashes"), &samples).await;
    assert!(live.unwrap_err().message.contains("safe"));
    let missing = engine.transcribe(Arc::new(samples), &request("unknown"), |_| {}).await.unwrap_err();
    assert_eq!(missing.kind, ProblemKind::ModelMissing);

    let listener = engine.listen(request("good"), |_| {});
    listener.push(Arc::new(sound(&[(1.0, true)])));
    listener.cancel();
}
