//! The writing model: any OpenAI-compatible server, on this computer or in the cloud, and
//! Anthropic in its own format.

use crate::http::{self, Failure};
use crate::providers::{self, facts, runs_here, Account};
use crate::{problem, Engine, Result};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use talx_core::{prompt::Prompt, Problem, ProblemKind, ProviderId, WritingSettings};

pub(crate) async fn write(
    engine: &Engine,
    writing: &WritingSettings,
    prompt: &Prompt,
) -> Result<String> {
    let Some(provider) = writing.provider else {
        return Err(problem(
            ProblemKind::WritingModelMissing,
            "Set up a writing model first.",
        ));
    };
    let account = open(engine, provider, &writing.base_url).await?;
    let model = match writing.model.trim() {
        "" => default_model(&account).await?,
        model => model.to_owned(),
    };
    let answer = if provider == ProviderId::Anthropic {
        claude(&account, &model, prompt).await
    } else {
        chat(&account, &model, prompt).await
    };
    answer.map_err(|mut problem| {
        if problem.kind == ProblemKind::ModelMissing {
            problem.kind = ProblemKind::WritingModelMissing;
        }
        problem
    })
}

async fn open(engine: &Engine, provider: ProviderId, base_url: &str) -> Result<Account> {
    let keys = engine.keys();
    if !runs_here(provider) && provider != ProviderId::Custom {
        if facts(provider).writing_model.is_empty() {
            return Err(problem(
                ProblemKind::WritingModelMissing,
                format!(
                    "{} can listen but not write. Choose another writing model.",
                    facts(provider).name
                ),
            ));
        }
        return Account::open(keys, provider).await;
    }
    let key = if keys.has(provider) {
        Some(keys.require(provider, facts(provider).name).await?)
    } else {
        None
    };
    let mut account = Account::server(provider, key, base_url)?;
    if provider == ProviderId::LlamaServer {
        account.base = providers::llama_address()
            .await
            .unwrap_or(&account.base)
            .to_owned();
    }
    Ok(account)
}

/// Your own server may not have the model we would suggest, so it is asked what it has.
async fn default_model(account: &Account) -> Result<String> {
    let default = facts(account.provider).writing_model;
    if !runs_here(account.provider) && !default.is_empty() {
        return Ok(default.to_owned());
    }
    // The suggested model comes first when it is there.
    let models = providers::usable_models(account).await?;
    models.into_iter().next().ok_or_else(|| {
        problem(
            ProblemKind::WritingModelMissing,
            format!(
                "{} has no writing model yet. Add one there first.",
                account.name
            ),
        )
    })
}

/// 12 seconds is all a dictation can wait. Long texts get more, and so does a server on this
/// computer that may have to load its model first.
fn limit(account: &Account, model: &str, prompt: &Prompt) -> Duration {
    let writing =
        Duration::from_secs(u64::from(prompt.max_tokens.saturating_sub(1000) / 50).min(108));
    let first = match account.base.as_str() {
        base if !http::is_local(base) => 12,
        base if LOADED
            .lock()
            .as_ref()
            .and_then(|used| used.get(&loaded_key(base, model)))
            .is_some_and(|used| used.elapsed() < STAYS_LOADED) =>
        {
            20
        }
        _ => 60,
    };
    Duration::from_secs(first) + writing
}

/// Ollama unloads a model after five unused minutes.
const STAYS_LOADED: Duration = Duration::from_secs(4 * 60);
static LOADED: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);

fn loaded_key(base: &str, model: &str) -> String {
    format!("{base} {model}")
}

async fn chat(account: &Account, model: &str, prompt: &Prompt) -> Result<String> {
    let mut body = json!({
        "model": model,
        "messages": [{ "role": "system", "content": prompt.system }, { "role": "user", "content": prompt.user }],
        "stream": false,
    });
    let plain = body.clone();
    tune(&mut body, account.provider, model, prompt.max_tokens);

    let limit = limit(account, model, prompt);
    let send = |body: Value| async move {
        http::exchange(account.name, limit, || {
            Ok(account.post(chat_path(account.provider))?.json(&body))
        })
        .await
    };
    let answer = match send(body).await {
        // Not every model knows every setting. Writing without them beats not writing.
        Err(Failure::Refused {
            status: 400 | 422,
            body,
        }) if blames_a_setting(&body) => send(plain).await,
        answer => answer,
    };
    let answer = answer.map_err(|failure| failure.into_problem(account.name))?;
    if http::is_local(&account.base) {
        LOADED
            .lock()
            .get_or_insert_default()
            .insert(loaded_key(&account.base, model), Instant::now());
    }

    let choice = answer
        .pointer("/choices/0")
        .ok_or_else(|| http::unreadable(account.name))?;
    let content = match &choice["message"]["content"] {
        Value::String(text) => text.clone(),
        Value::Array(parts) => text_of(parts),
        _ => String::new(),
    };
    match choice["finish_reason"].as_str() {
        Some("length") => Err(cut_off(account.name)),
        Some("content_filter") => Err(declined(account.name)),
        _ if choice["message"]["refusal"].is_string() => Err(declined(account.name)),
        _ => without_thoughts(&content, account.name),
    }
}

fn chat_path(provider: ProviderId) -> &'static str {
    if provider == ProviderId::Gemini {
        "/openai/chat/completions"
    } else {
        "/chat/completions"
    }
}

/// Tidying up a dictation needs no long thinking, and always the same answer. Thinking counts
/// towards the limit, so models that cannot stop thinking get more room.
fn tune(body: &mut Value, provider: ProviderId, model: &str, max_tokens: u32) {
    let roomy = max_tokens.saturating_add(1024).max(2048);
    let settings = match provider {
        ProviderId::Groq if model.contains("gpt-oss") => {
            json!({ "reasoning_effort": "low", "include_reasoning": false, "max_completion_tokens": roomy })
        }
        ProviderId::Groq if model.contains("qwen") => {
            json!({ "reasoning_effort": "none", "max_completion_tokens": roomy })
        }
        ProviderId::Groq => json!({ "max_completion_tokens": roomy }),
        ProviderId::Openai if model.starts_with("gpt-4") || model.starts_with("gpt-3") => {
            json!({ "temperature": 0, "max_completion_tokens": max_tokens })
        }
        ProviderId::Openai => json!({ "reasoning_effort": "none", "max_completion_tokens": roomy }),
        ProviderId::Gemini => json!({ "reasoning_effort": "minimal", "max_tokens": roomy }),
        ProviderId::Openrouter => {
            json!({ "reasoning": { "effort": "low", "exclude": true }, "max_tokens": roomy })
        }
        ProviderId::Mistral => json!({ "temperature": 0, "max_tokens": max_tokens }),
        ProviderId::Ollama | ProviderId::LlamaServer => {
            json!({ "reasoning_effort": "none", "temperature": 0, "max_tokens": roomy })
        }
        _ => json!({ "temperature": 0, "max_tokens": roomy }),
    };
    if let (Some(body), Value::Object(settings)) = (body.as_object_mut(), settings) {
        body.extend(settings);
    }
}

fn blames_a_setting(body: &str) -> bool {
    [
        "reasoning",
        "temperature",
        "max_tokens",
        "max_completion_tokens",
        "thinking",
    ]
    .iter()
    .any(|setting| body.contains(setting))
}

/// Anthropic's own format: <https://platform.claude.com/docs/en/api/messages>.
async fn claude(account: &Account, model: &str, prompt: &Prompt) -> Result<String> {
    let mut body = json!({
        "model": model,
        "max_tokens": prompt.max_tokens,
        "system": prompt.system,
        "messages": [{ "role": "user", "content": prompt.user }],
    });
    let plain = body.clone();
    body["thinking"] = json!({ "type": "disabled" });
    let limit = limit(account, model, prompt);
    let send = |body: Value| async move {
        http::exchange(account.name, limit, || {
            Ok(account.post("/messages")?.json(&body))
        })
        .await
    };
    let answer = match send(body).await {
        Err(Failure::Refused { status: 400, body }) if blames_a_setting(&body) => send(plain).await,
        answer => answer,
    };
    let answer = answer.map_err(|failure| failure.into_problem(account.name))?;
    let parts = answer["content"]
        .as_array()
        .ok_or_else(|| http::unreadable(account.name))?;
    match answer["stop_reason"].as_str() {
        Some("max_tokens") => Err(cut_off(account.name)),
        Some("refusal") => Err(declined(account.name)),
        _ => without_thoughts(&text_of(parts), account.name),
    }
}

fn text_of(parts: &[Value]) -> String {
    parts
        .iter()
        .filter(|part| part["type"] == "text")
        .filter_map(|part| part["text"].as_str())
        .collect()
}

/// Half an answer would lose the rest of what you said.
fn cut_off(name: &str) -> Problem {
    problem(ProblemKind::Unknown, format!("{name} stopped before the text was done. Try a shorter piece, or choose another writing model."))
}

fn declined(name: &str) -> Problem {
    problem(
        ProblemKind::Unknown,
        format!("{name} declined to write this. Choose another writing model."),
    )
}

/// Some models think out loud first. The opening tag is sometimes missing.
fn without_thoughts(answer: &str, name: &str) -> Result<String> {
    let written = match answer.rfind("</think>") {
        Some(end) => &answer[end + "</think>".len()..],
        None => answer.split("<think>").next().unwrap_or_default(),
    };
    let written = written.trim();
    if written.is_empty() {
        return Err(problem(
            ProblemKind::Unknown,
            format!("{name} sent back nothing. Try again, or choose another writing model."),
        ));
    }
    Ok(written.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::test_server::{Reply, Server};

    fn prompt() -> Prompt {
        Prompt {
            system: "Tidy up.".into(),
            user: "um hello".into(),
            max_tokens: 100,
        }
    }
    fn says(content: &str) -> Reply {
        Reply::json(
            200,
            json!({ "choices": [{ "message": { "content": content }, "finish_reason": "stop" }] })
                .to_string(),
        )
    }

    #[tokio::test]
    async fn each_provider_gets_the_settings_it_knows() {
        use ProviderId::*;
        let cases = [
            (
                Groq,
                "openai/gpt-oss-20b",
                json!({ "reasoning_effort": "low", "include_reasoning": false, "max_completion_tokens": 2048 }),
                "/chat/completions",
            ),
            (
                Openai,
                "gpt-6-luna",
                json!({ "reasoning_effort": "none", "max_completion_tokens": 2048 }),
                "/chat/completions",
            ),
            (
                Gemini,
                "gemini-3.5-flash-lite",
                json!({ "reasoning_effort": "minimal", "max_tokens": 2048 }),
                "/openai/chat/completions",
            ),
            (
                Mistral,
                "ministral-8b-2512",
                json!({ "temperature": 0, "max_tokens": 100 }),
                "/chat/completions",
            ),
            (
                Openrouter,
                "openai/gpt-oss-20b",
                json!({ "reasoning": { "effort": "low", "exclude": true }, "max_tokens": 2048 }),
                "/chat/completions",
            ),
            (
                Ollama,
                "qwen3.5:4b",
                json!({ "reasoning_effort": "none", "temperature": 0, "max_tokens": 2048 }),
                "/chat/completions",
            ),
            (
                Custom,
                "mine",
                json!({ "temperature": 0, "max_tokens": 2048 }),
                "/chat/completions",
            ),
        ];
        for (provider, model, settings, path) in cases {
            let server = Server::start(vec![says("Hello.")]).await;
            let answer = chat(
                &Account::for_test(provider, server.url("")),
                model,
                &prompt(),
            )
            .await
            .unwrap();
            assert_eq!(answer, "Hello.");
            let seen = &server.seen()[0];
            let mut expected = json!({ "model": model, "stream": false, "messages": [{ "role": "system", "content": "Tidy up." }, { "role": "user", "content": "um hello" }] });
            expected
                .as_object_mut()
                .unwrap()
                .extend(settings.as_object().unwrap().clone());
            assert_eq!(
                (seen.json(), seen.path.as_str()),
                (expected, path),
                "{provider:?}"
            );
            assert_eq!(seen.headers["authorization"], "Bearer not-a-real-key");
        }
    }

    #[tokio::test]
    async fn anthropic_in_its_own_format() {
        let reply = json!({ "content": [{ "type": "thinking", "thinking": "hm" }, { "type": "text", "text": "Hello." }], "stop_reason": "end_turn" });
        let server = Server::start(vec![
            Reply::json(200, reply.to_string()),
            Reply::json(200, r#"{"content":[],"stop_reason":"refusal"}"#),
        ])
        .await;
        let account = Account::for_test(ProviderId::Anthropic, server.url(""));
        assert_eq!(
            claude(&account, "claude-haiku-5-5", &prompt())
                .await
                .unwrap(),
            "Hello."
        );
        assert!(claude(&account, "claude-haiku-5-5", &prompt())
            .await
            .unwrap_err()
            .message
            .contains("declined"));
        let seen = &server.seen()[0];
        assert_eq!(
            (
                seen.path.as_str(),
                seen.headers["x-api-key"].as_str(),
                seen.headers["anthropic-version"].as_str()
            ),
            ("/messages", "not-a-real-key", "2026-10-21")
        );
        let expected = json!({ "model": "claude-haiku-5-5", "max_tokens": 100, "system": "Tidy up.", "thinking": { "type": "disabled" }, "messages": [{ "role": "user", "content": "um hello" }] });
        assert_eq!(seen.json(), expected);
    }

    #[tokio::test]
    async fn a_refused_setting_is_left_out_the_second_time() {
        let refusal = r#"{"error":{"message":"Unsupported value: 'reasoning_effort' does not support 'none'"}}"#;
        let server = Server::start(vec![Reply::json(400, refusal), says("Hello.")]).await;
        assert_eq!(
            chat(
                &Account::for_test(ProviderId::Openai, server.url("")),
                "gpt-5-mini",
                &prompt()
            )
            .await
            .unwrap(),
            "Hello."
        );
        assert!(server.seen()[1].json().get("reasoning_effort").is_none());
    }

    #[tokio::test]
    async fn half_an_answer_is_a_problem() {
        let reply =
            json!({ "choices": [{ "message": { "content": "Hel" }, "finish_reason": "length" }] });
        let server = Server::start(vec![Reply::json(200, reply.to_string())]).await;
        assert!(chat(
            &Account::for_test(ProviderId::Groq, server.url("")),
            "m",
            &prompt()
        )
        .await
        .unwrap_err()
        .message
        .contains("stopped before"));
    }

    #[test]
    fn thoughts_are_removed() {
        assert_eq!(
            without_thoughts("<think>\nhm\n</think>\n\nHello.", "X").unwrap(),
            "Hello."
        );
        assert_eq!(
            without_thoughts("hm\n</think>Hello.", "X").unwrap(),
            "Hello."
        );
        assert!(without_thoughts("<think>never done", "X").is_err());
    }

    #[test]
    fn the_first_call_to_this_computer_may_take_longer() {
        let account = |provider, base: &str| Account::for_test(provider, base.into());
        let seconds = |account: &Account, max_tokens| {
            limit(
                account,
                "m",
                &Prompt {
                    max_tokens,
                    ..prompt()
                },
            )
            .as_secs()
        };
        assert_eq!(
            seconds(&account(ProviderId::Groq, "https://api.example.com"), 500),
            12
        );
        assert_eq!(
            seconds(&account(ProviderId::Groq, "https://api.example.com"), 2000),
            32
        );
        let ollama = account(ProviderId::Ollama, "http://localhost:1/v1");
        assert_eq!(seconds(&ollama, 500), 60);
        LOADED
            .lock()
            .get_or_insert_default()
            .insert(loaded_key(&ollama.base, "m"), Instant::now());
        assert_eq!(seconds(&ollama, 500), 20);
    }
}
