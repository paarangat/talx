//! Hears a sound file the way Talx does: `cargo run --example hear -- <data dir> <model id> <file>`.
//! Downloads the model into `<data dir>/models` when it is not there.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use talx_core::{Place, Settings};
use talx_engine::{audio, listen::Heard, run_worker_if_asked, Engine, EngineConfig, Request, RATE};

#[tokio::main]
async fn main() {
    run_worker_if_asked();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [data_dir, model, file] = &arguments[..] else {
        eprintln!("hear <data dir> <model id> <file>");
        return;
    };
    let config = EngineConfig {
        data_dir: data_dir.into(),
        resource_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources"),
        worker_exe: std::env::current_exe().expect("this program has a path"),
    };
    let engine = Engine::new(config, |model| {
        eprintln!("{} {:?} {} of {}", model.name, model.state, model.downloaded_bytes, model.size_bytes)
    });
    let mut speech = Settings::default().speech;
    speech.place = Place::Device;
    speech.local_model.clone_from(model);
    speech.live_words = true;
    let request = Request { speech, vocabulary: Vec::new(), piece_after_ms: None };

    if let Err(problem) = hear(&engine, request, file).await {
        eprintln!("{:?}: {}", problem.kind, problem.message);
    }
}

async fn hear(engine: &Engine, request: Request, file: &str) -> talx_engine::Result<()> {
    engine.local().download(&request.speech.local_model).await?;
    let samples = Arc::new(audio::read_file(file.as_ref())?);
    println!("{:.1} seconds of sound", samples.len() as f32 / RATE as f32);

    let begun = Instant::now();
    let whole = engine.transcribe(samples.clone(), &request, |_| {}).await?;
    println!("whole, {:.1} s: {whole:?}", begun.elapsed().as_secs_f32());

    // As fast as somebody speaks.
    let listener = engine.listen(request, |heard| match heard {
        Heard::Words(words) => println!("  {} | {}", words.settled, words.moving),
        Heard::Piece(_) | Heard::Quiet { .. } => {}
    });
    let mut chunks = tokio::time::interval(std::time::Duration::from_millis(100));
    for chunk in samples.chunks(RATE as usize / 10) {
        chunks.tick().await;
        listener.push(Arc::new(chunk.to_vec()));
    }
    let stopped = Instant::now();
    let live = listener.finish().await?;
    println!("live, {:.2} s after the end: {live:?}", stopped.elapsed().as_secs_f32());
    Ok(())
}
