//! Who can listen and who can write, and whether they are ready.

use crate::keys::Keys;
use crate::{http, problem, Engine, Result};
use reqwest::header::{HeaderValue, AUTHORIZATION};
use reqwest::{Method, RequestBuilder, Url};
use serde_json::Value;
use std::time::Duration;
use talx_core::{KeyCheck, Problem, ProblemKind, Provider, ProviderId, WritingSettings};
use ProviderId::*;

const EVERYONE: [ProviderId; 14] = [
    Groq,
    Openai,
    Deepgram,
    Elevenlabs,
    Assemblyai,
    Soniox,
    Mistral,
    Gemini,
    Anthropic,
    Openrouter,
    Ollama,
    LmStudio,
    LlamaServer,
    Custom,
];
/// Time a server on this computer gets to answer before it counts as not running.
const PROBE: Duration = Duration::from_millis(200);
const CHECK: Duration = Duration::from_secs(10);

/// What does not change about a provider. Models and addresses were checked in December 2026.
pub(crate) struct Facts {
    pub name: &'static str,
    /// Shown as the engine of a dictation.
    pub engine: &'static str,
    /// Ends with where to read what the provider keeps, because that is theirs to say.
    blurb: &'static str,
    key_url: &'static str,
    /// Everything before "/chat/completions" and the like.
    base: &'static str,
    /// A second address some providers use: AssemblyAI's account, Soniox' live service.
    second: &'static str,
    /// Empty: cannot do this.
    pub speech_model: &'static str,
    pub writing_model: &'static str,
}

const NOTHING: Facts = Facts {
    name: "",
    engine: "",
    blurb: "",
    key_url: "",
    base: "",
    second: "",
    speech_model: "",
    writing_model: "",
};

pub(crate) const fn facts(provider: ProviderId) -> Facts {
    match provider {
        Groq => Facts {
            name: "Groq",
            engine: "Groq Whisper",
            blurb: "Very fast, with 100 free requests a day. What Groq keeps: groq.com/privacy-policy",
            key_url: "https://console.groq.com/keys",
            base: "https://api.groq.com/openai/v1",
            speech_model: "whisper-large-v3-turbo",
            writing_model: "openai/gpt-oss-20b",
            ..NOTHING
        },
        Openai => Facts {
            name: "OpenAI",
            engine: "OpenAI Transcribe",
            blurb: "Accurate in many languages. You pay for what you use. What OpenAI keeps: openai.com/policies/privacy-policy",
            key_url: "https://platform.openai.com/api-keys",
            base: "https://api.openai.com/v1",
            speech_model: "gpt-transcribe",
            writing_model: "gpt-6-luna",
            ..NOTHING
        },
        Deepgram => Facts {
            name: "Deepgram",
            engine: "Deepgram Nova",
            blurb: "Fast, and good with several languages at once. What Deepgram keeps: deepgram.com/privacy",
            key_url: "https://console.deepgram.com",
            base: "https://api.deepgram.com/v1",
            speech_model: "nova-3",
            ..NOTHING
        },
        Elevenlabs => Facts {
            name: "ElevenLabs",
            engine: "ElevenLabs Scribe",
            blurb: "Very accurate, and leaves out filler words. What ElevenLabs keeps: elevenlabs.io/privacy-policy",
            key_url: "https://elevenlabs.io/app/settings/api-keys",
            base: "https://api.elevenlabs.io/v1",
            speech_model: "scribe_v3",
            ..NOTHING
        },
        Assemblyai => Facts {
            name: "AssemblyAI",
            engine: "AssemblyAI",
            blurb: "Accurate with names and rare words. What AssemblyAI keeps: assemblyai.com/legal/privacy-policy",
            key_url: "https://www.assemblyai.com/dashboard/api-keys",
            base: "https://sync.assemblyai.com/v1",
            second: "https://api.assemblyai.com/v2",
            speech_model: "universal-3-6-pro",
            ..NOTHING
        },
        Soniox => Facts {
            name: "Soniox",
            engine: "Soniox",
            blurb: "Shows words while you speak, in 60 languages. What Soniox keeps: soniox.com/policies/privacy-policy",
            key_url: "https://console.soniox.com",
            base: "https://api.soniox.com/v1",
            second: "https://stt-rt.soniox.com",
            speech_model: "stt-rt-v6",
            ..NOTHING
        },
        Mistral => Facts {
            name: "Mistral",
            engine: "Mistral Voxtral",
            blurb: "A European provider. What Mistral keeps: legal.mistral.ai/terms/privacy-policy",
            key_url: "https://console.mistral.ai/api-keys",
            base: "https://api.mistral.ai/v1",
            speech_model: "voxtral-mini-transcribe-3-1",
            writing_model: "ministral-8b-2512",
            ..NOTHING
        },
        Gemini => Facts {
            name: "Gemini",
            engine: "Gemini",
            blurb: "300 free recordings a day. On the free plan Google uses what you send to train its models: ai.google.dev/gemini-api/terms",
            key_url: "https://aistudio.google.com/apikey",
            base: "https://generativelanguage.googleapis.com/v1beta",
            speech_model: "gemini-transcribe-1",
            writing_model: "gemini-3.5-flash-lite",
            ..NOTHING
        },
        Anthropic => Facts {
            name: "Anthropic",
            blurb: "Claude, for careful writing. What Anthropic keeps: anthropic.com/legal/privacy",
            key_url: "https://platform.claude.com/settings/keys",
            base: "https://api.anthropic.com/v1",
            writing_model: "claude-haiku-5-5",
            ..NOTHING
        },
        Openrouter => Facts {
            name: "OpenRouter",
            engine: "OpenRouter",
            blurb: "Hundreds of models with one key. What is kept depends on the model: openrouter.ai/privacy",
            key_url: "https://openrouter.ai/settings/keys",
            base: "https://openrouter.ai/api/v1",
            speech_model: "openai/whisper-large-v3-turbo",
            writing_model: "openai/gpt-oss-20b",
            ..NOTHING
        },
        Ollama => Facts {
            name: "Ollama",
            blurb: "Runs on this computer. Your words stay here.",
            base: "http://localhost:11434/v1",
            writing_model: "qwen3.5:4b",
            ..NOTHING
        },
        LmStudio => Facts { name: "LM Studio", blurb: "Runs on this computer. Your words stay here.", base: "http://localhost:1234/v1", ..NOTHING },
        LlamaServer => Facts {
            name: "llama-server",
            blurb: "Runs on this computer. Your words stay here.",
            base: "http://127.0.0.1:9931/v1",
            // The port before it moved to 9931.
            second: "http://127.0.0.1:8080/v1",
            ..NOTHING
        },
        Custom => Facts { name: "Your server", blurb: "Any server that works like OpenAI's. Your words go to the address you enter.", ..NOTHING },
    }
}

pub(crate) fn runs_here(provider: ProviderId) -> bool {
    matches!(provider, Ollama | LmStudio | LlamaServer)
}

/// A provider together with your key, ready to be asked.
#[derive(Clone)]
pub(crate) struct Account {
    pub provider: ProviderId,
    pub name: &'static str,
    pub base: String,
    pub second: String,
    key: String,
}

impl Account {
    pub fn new(provider: ProviderId, key: String) -> Self {
        let facts = facts(provider);
        Self {
            provider,
            name: facts.name,
            base: facts.base.into(),
            second: facts.second.into(),
            key,
        }
    }

    pub async fn open(keys: &Keys, provider: ProviderId) -> Result<Self> {
        Ok(Self::new(
            provider,
            keys.require(provider, facts(provider).name).await?,
        ))
    }

    /// A server that you run or chose yourself. The key is optional.
    pub fn server(provider: ProviderId, key: Option<String>, base_url: &str) -> Result<Self> {
        let mut account = Self::new(provider, key.unwrap_or_default());
        if provider != LlamaServer && !base_url.trim().is_empty() {
            account.base = tidy_address(base_url).ok_or_else(|| problem(ProblemKind::Unknown, "This address does not look right. It should look like http://localhost:1234/v1."))?;
        }
        if account.base.is_empty() {
            return Err(problem(
                ProblemKind::WritingModelMissing,
                "Enter the address of your server first.",
            ));
        }
        Ok(account)
    }

    #[cfg(test)]
    pub fn for_test(provider: ProviderId, base: String) -> Self {
        Self {
            second: base.clone(),
            base,
            ..Self::new(provider, "not-a-real-key".into())
        }
    }

    pub fn post(&self, path: &str) -> Result<RequestBuilder> {
        self.request(Method::POST, &format!("{}{path}", self.base))
    }

    pub fn get(&self, path: &str) -> Result<RequestBuilder> {
        self.request(Method::GET, &format!("{}{path}", self.base))
    }

    /// Adds the key the way this provider wants it.
    pub fn request(&self, method: Method, url: &str) -> Result<RequestBuilder> {
        let request = http::client(url)?.request(method, url);
        let (header, value) = match self.provider {
            _ if self.key.is_empty() => return Ok(request),
            Deepgram => (AUTHORIZATION.as_str(), format!("Token {}", self.key)),
            Assemblyai => (AUTHORIZATION.as_str(), self.key.clone()),
            Elevenlabs => ("xi-api-key", self.key.clone()),
            // Its OpenAI-style half wants the key like OpenAI does.
            Gemini if !url.contains("/openai/") => ("x-goog-api-key", self.key.clone()),
            Anthropic => ("x-api-key", self.key.clone()),
            _ => (AUTHORIZATION.as_str(), format!("Bearer {}", self.key)),
        };
        let mut value = HeaderValue::from_str(&value).map_err(|_| http::refused_key(self.name))?;
        value.set_sensitive(true);
        let request = request.header(header, value);
        Ok(if self.provider == Anthropic {
            request.header("anthropic-version", "2026-10-21")
        } else {
            request
        })
    }
}

/// Accepts what people paste: without "http://", without "/v1", or with the full path of a call.
fn tidy_address(typed: &str) -> Option<String> {
    let typed = typed
        .trim()
        .trim_end_matches('/')
        .trim_end_matches("/chat/completions");
    let with_scheme = if typed.contains("://") {
        typed.to_owned()
    } else {
        format!("http://{typed}")
    };
    let url = Url::parse(&with_scheme)
        .ok()
        .filter(|url| url.has_host() && matches!(url.scheme(), "http" | "https"))?;
    let address = url.as_str().trim_end_matches('/');
    Some(if url.path() == "/" {
        format!("{address}/v1")
    } else {
        address.to_owned()
    })
}

pub(crate) async fn list(engine: &Engine, writing: &WritingSettings) -> Vec<Provider> {
    everyone(engine.keys(), writing).await
}

async fn everyone(keys: &Keys, writing: &WritingSettings) -> Vec<Provider> {
    let address = |provider| {
        if writing.provider == Some(provider) {
            writing.base_url.as_str()
        } else {
            ""
        }
    };
    let (ollama, lm_studio, llama) = tokio::join!(
        answers(Ollama, address(Ollama)),
        answers(LmStudio, address(LmStudio)),
        llama_address()
    );
    EVERYONE
        .into_iter()
        .map(|id| {
            let facts = facts(id);
            let local = runs_here(id);
            let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
            Provider {
                id,
                name: facts.name.into(),
                blurb: facts.blurb.into(),
                speech: !facts.speech_model.is_empty(),
                writing: local || id == Custom || !facts.writing_model.is_empty(),
                local,
                needs_key: !local && id != Custom,
                has_key: keys.has(id),
                reachable: match id {
                    Ollama => Some(ollama),
                    LmStudio => Some(lm_studio),
                    LlamaServer => Some(llama.is_some()),
                    _ => None,
                },
                key_url: some(facts.key_url),
                default_speech_model: some(facts.speech_model),
                default_writing_model: some(facts.writing_model),
            }
        })
        .collect()
}

async fn answers(provider: ProviderId, base_url: &str) -> bool {
    match Account::server(provider, None, base_url) {
        Ok(account) => probe(&account.base).await,
        Err(_) => false,
    }
}

/// Where llama-server runs, if it does.
pub(crate) async fn llama_address() -> Option<&'static str> {
    const LLAMA: Facts = facts(LlamaServer);
    let (new, old) = tokio::join!(probe(LLAMA.base), probe(LLAMA.second));
    new.then_some(LLAMA.base).or(old.then_some(LLAMA.second))
}

/// Other programs use these ports too, so the answer has to look like a list of models.
async fn probe(base: &str) -> bool {
    let look = async {
        let url = format!("{base}/models");
        let models: Value = http::client(&url)
            .ok()?
            .get(&url)
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        models
            .get("data")
            .filter(|data| data.is_array() || data.is_null())
            .map(drop)
    };
    tokio::time::timeout(PROBE, look)
        .await
        .ok()
        .flatten()
        .is_some()
}

pub(crate) async fn check(
    engine: &Engine,
    provider: ProviderId,
    key: Option<&str>,
    base_url: &str,
) -> KeyCheck {
    let checked = async {
        let account = account_to_check(engine.keys(), provider, key, base_url).await?;
        usable_models(&account).await
    };
    match checked.await {
        Ok(models) => KeyCheck {
            ok: true,
            problem: None,
            models,
        },
        Err(problem) => KeyCheck {
            ok: false,
            problem: Some(problem),
            models: vec![],
        },
    }
}

async fn account_to_check(
    keys: &Keys,
    provider: ProviderId,
    key: Option<&str>,
    base_url: &str,
) -> Result<Account> {
    let pasted = key.map(tidy_key).filter(|key| !key.is_empty());
    if runs_here(provider) || provider == Custom {
        let key = match pasted {
            None if keys.has(provider) => Some(keys.require(provider, facts(provider).name).await?),
            pasted => pasted,
        };
        let mut account = Account::server(provider, key, base_url)?;
        if provider == LlamaServer {
            account.base = llama_address().await.unwrap_or(&account.base).to_owned();
        }
        return Ok(account);
    }
    match pasted {
        Some(key) => match wrong_key(provider, &key) {
            Some(problem) => Err(problem),
            None => Ok(Account::new(provider, key)),
        },
        None => Account::open(keys, provider).await,
    }
}

/// Copying a key often brings along spaces, quotes or the word in front of it.
fn tidy_key(key: &str) -> String {
    let edge = |c: char| c.is_whitespace() || "\"'`,;\u{200B}\u{FEFF}".contains(c);
    let key = key.trim_matches(edge);
    key.strip_prefix("Bearer ")
        .unwrap_or(key)
        .trim_matches(edge)
        .to_owned()
}

/// Catches keys pasted into the wrong place, before they are sent to the wrong company.
fn wrong_key(provider: ProviderId, key: &str) -> Option<Problem> {
    let name = facts(provider).name;
    if key.chars().any(|c| !c.is_ascii_graphic()) {
        return Some(problem(
            ProblemKind::KeyRejected,
            format!("This does not look like a key. Copy it again from {name}."),
        ));
    }
    // Longer beginnings first: Anthropic and OpenRouter keys start like OpenAI's.
    const BEGINNINGS: &[(&str, ProviderId)] = &[
        ("gsk_", Groq),
        ("sk-ant-", Anthropic),
        ("sk-or-", Openrouter),
        ("sk-", Openai),
        ("sk_", Elevenlabs),
        ("AIza", Gemini),
    ];
    let (_, owner) = BEGINNINGS
        .iter()
        .find(|(beginning, _)| key.starts_with(beginning))?;
    if *owner == provider {
        return None;
    }
    let owner = facts(*owner).name;
    let article = if owner.starts_with(['A', 'E', 'O']) {
        "an"
    } else {
        "a"
    };
    Some(problem(
        ProblemKind::KeyRejected,
        format!("That looks like {article} {owner} key. Paste your {name} key here."),
    ))
}

/// Asks the provider something cheap that needs a valid key, and returns the models that can write.
pub(crate) async fn usable_models(account: &Account) -> Result<Vec<String>> {
    let provider = account.provider;
    let get = |url: String| async move {
        http::exchange(account.name, CHECK, || account.request(Method::GET, &url)).await
    };
    let base = &account.base;
    let answer = match provider {
        Deepgram => get(format!("{base}/projects")).await,
        Elevenlabs => get(format!("{base}/user")).await,
        Assemblyai => get(format!("{}/transcript?limit=1", account.second)).await,
        Gemini => get(format!("{base}/models?pageSize=1000")).await,
        Anthropic => get(format!("{base}/models?limit=1000")).await,
        // Its list of models is open to everyone, so it says nothing about the key.
        Openrouter => match get(format!("{base}/key")).await {
            Ok(_) => get(format!("{base}/models")).await,
            refused => refused,
        },
        _ => get(format!("{base}/models")).await,
    };
    let default = facts(provider).writing_model;
    match answer {
        Ok(answer) => Ok(writing_models(provider, default, &answer)),
        // A real key that may listen or write, but not look around. Good enough.
        Err(http::Failure::Refused {
            status: 401 | 403,
            body,
        }) if says_key_is_real(&body) => Ok(if default.is_empty() {
            vec![]
        } else {
            vec![default.to_owned()]
        }),
        Err(failure) => Err(failure.into_problem(account.name)),
    }
}

fn says_key_is_real(body: &str) -> bool {
    let body = body.to_ascii_lowercase();
    [
        "missing_permissions",
        "insufficient_permissions",
        "missing scopes",
        "insufficient permissions",
    ]
    .iter()
    .any(|words| body.contains(words))
}

/// Only models that can take part in a chat, the default first, then by name.
fn writing_models(provider: ProviderId, default: &str, answer: &Value) -> Vec<String> {
    if matches!(provider, Deepgram | Elevenlabs | Assemblyai | Soniox) {
        return vec![];
    }
    let models = answer
        .get("data")
        .or_else(|| answer.get("models"))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut names: Vec<String> = models
        .iter()
        .filter(|model| can_write(provider, model))
        .filter_map(model_name)
        .map(str::to_owned)
        .collect();
    names.sort_by_key(|name| (name != default, name.to_lowercase()));
    names.dedup();
    names
}

fn model_name(model: &Value) -> Option<&str> {
    let name = model.get("id").or_else(|| model.get("name"))?.as_str()?;
    Some(name.trim_start_matches("models/"))
}

fn can_write(provider: ProviderId, model: &Value) -> bool {
    const OTHER_JOBS: &[&str] = &[
        "whisper",
        "transcribe",
        "tts",
        "speech",
        "audio",
        "voxtral",
        "orpheus",
        "realtime",
        "live",
        "image",
        "vision-preview",
        "video",
        "embed",
        "rerank",
        "bge-",
        "moderation",
        "guard",
        "ocr",
        "instruct-0914",
        "search",
        "robotics",
        "computer-use",
        "compound",
        "sora",
        "dall-e",
        "babbage",
        "davinci",
    ];
    let Some(name) = model_name(model).map(str::to_ascii_lowercase) else {
        return false;
    };
    if OTHER_JOBS.iter().any(|job| name.contains(job)) {
        return false;
    }
    let list_has = |place: &str, wanted: &str| {
        model
            .pointer(place)
            .and_then(Value::as_array)
            .is_some_and(|list| list.iter().any(|item| item == wanted))
    };
    match provider {
        Groq => model.get("active") != Some(&Value::Bool(false)),
        // Leaves out the dated copies of the same model.
        Openai => {
            (name.starts_with("gpt-") || name.starts_with(['o']))
                && !name
                    .split('-')
                    .any(|part| part.len() == 4 && part.starts_with("20"))
        }
        Gemini => {
            (name.starts_with("gemini-") || name.starts_with("gemma-"))
                && list_has("/supportedGenerationMethods", "generateContent")
        }
        Mistral => model.pointer("/capabilities/completion_chat") != Some(&Value::Bool(false)),
        Openrouter => {
            list_has("/architecture/input_modalities", "text")
                && model.pointer("/architecture/output_modalities")
                    == Some(&serde_json::json!(["text"]))
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::test_server::{Reply, Server};

    async fn models(provider: ProviderId, replies: Vec<Reply>) -> (Result<Vec<String>>, Server) {
        let server = Server::start(replies).await;
        (
            usable_models(&Account::for_test(provider, server.url("/v1"))).await,
            server,
        )
    }

    #[tokio::test]
    async fn every_check_sends_the_key_the_providers_way() {
        let cases = [
            (Groq, "/v1/models", "authorization", "Bearer not-a-real-key"),
            (
                Openai,
                "/v1/models",
                "authorization",
                "Bearer not-a-real-key",
            ),
            (
                Mistral,
                "/v1/models",
                "authorization",
                "Bearer not-a-real-key",
            ),
            (
                Soniox,
                "/v1/models",
                "authorization",
                "Bearer not-a-real-key",
            ),
            (
                Openrouter,
                "/v1/key",
                "authorization",
                "Bearer not-a-real-key",
            ),
            (
                Deepgram,
                "/v1/projects",
                "authorization",
                "Token not-a-real-key",
            ),
            (
                Assemblyai,
                "/v1/transcript?limit=1",
                "authorization",
                "not-a-real-key",
            ),
            (Elevenlabs, "/v1/user", "xi-api-key", "not-a-real-key"),
            (
                Gemini,
                "/v1/models?pageSize=1000",
                "x-goog-api-key",
                "not-a-real-key",
            ),
            (
                Anthropic,
                "/v1/models?limit=1000",
                "x-api-key",
                "not-a-real-key",
            ),
        ];
        for (provider, path, header, value) in cases {
            let (models, server) = models(
                provider,
                vec![Reply::json(200, "{}"), Reply::json(200, "{}")],
            )
            .await;
            assert_eq!(models.unwrap(), Vec::<String>::new());
            let seen = &server.seen()[0];
            assert_eq!(
                (seen.path.as_str(), seen.headers[header].as_str()),
                (path, value)
            );
        }
    }

    #[tokio::test]
    async fn lists_only_models_that_can_write_with_the_default_first() {
        let groq = r#"{"data":[{"id":"whisper-large-v3"},{"id":"qwen/qwen3.8-27b","active":true},{"id":"openai/gpt-oss-20b"},{"id":"groq/compound"},{"id":"openai/gpt-oss-120b"}]}"#;
        assert_eq!(
            models(Groq, vec![Reply::json(200, groq)]).await.0.unwrap(),
            [
                "openai/gpt-oss-20b",
                "openai/gpt-oss-120b",
                "qwen/qwen3.8-27b"
            ]
        );

        let gemini = r#"{"models":[{"name":"models/gemini-9","supportedGenerationMethods":["generateContent"]},{"name":"models/gemini-embedding-1","supportedGenerationMethods":["embedContent"]},{"name":"models/gemini-3.5-flash-lite","supportedGenerationMethods":["generateContent"]}]}"#;
        assert_eq!(
            models(Gemini, vec![Reply::json(200, gemini)])
                .await
                .0
                .unwrap(),
            ["gemini-3.5-flash-lite", "gemini-9"]
        );

        let openai = r#"{"data":[{"id":"gpt-5.4-mini"},{"id":"gpt-5.4-mini-2026-03-17"},{"id":"gpt-6-luna"},{"id":"gpt-transcribe"},{"id":"omni-moderation-latest"},{"id":"text-embedding-3-small"}]}"#;
        assert_eq!(
            models(Openai, vec![Reply::json(200, openai)])
                .await
                .0
                .unwrap(),
            ["gpt-6-luna", "gpt-5.4-mini"]
        );

        let router = r#"{"data":[{"id":"a/draws","architecture":{"input_modalities":["text"],"output_modalities":["image"]}},{"id":"b/writes","architecture":{"input_modalities":["text","image"],"output_modalities":["text"]}}]}"#;
        assert_eq!(
            models(
                Openrouter,
                vec![Reply::json(200, "{}"), Reply::json(200, router)]
            )
            .await
            .0
            .unwrap(),
            ["b/writes"]
        );
    }

    #[tokio::test]
    async fn tells_a_bad_key_from_a_limited_one() {
        let bad = models(
            Elevenlabs,
            vec![Reply::json(
                401,
                r#"{"detail":{"status":"invalid_api_key"}}"#,
            )],
        )
        .await
        .0
        .unwrap_err();
        assert_eq!(
            (bad.kind, bad.message.as_str()),
            (
                ProblemKind::KeyRejected,
                "ElevenLabs did not accept this key."
            )
        );
        let limited = models(
            Elevenlabs,
            vec![Reply::json(
                401,
                r#"{"detail":{"status":"missing_permissions"}}"#,
            )],
        )
        .await;
        assert!(limited.0.unwrap().is_empty());
        let limited = models(
            Openai,
            vec![Reply::json(
                403,
                r#"{"error":{"message":"Missing scopes: api.model.read"}}"#,
            )],
        )
        .await;
        assert_eq!(limited.0.unwrap(), ["gpt-6-luna"]);
    }

    #[tokio::test]
    async fn a_key_in_the_wrong_place_is_not_sent() {
        let dir = tempfile::tempdir().unwrap();
        let keys = Keys::new(dir.path());
        let paste = |provider, key: &'static str| account_to_check(&keys, provider, Some(key), "");
        let wrong = paste(Groq, " sk-proj-abc ").await.err().unwrap();
        assert_eq!(
            wrong.message,
            "That looks like an OpenAI key. Paste your Groq key here."
        );
        assert_eq!(
            paste(Openai, "gsk_abc").await.err().unwrap().message,
            "That looks like a Groq key. Paste your OpenAI key here."
        );
        assert!(paste(Openai, "sk-or-v1-abc").await.is_err());
        assert!(paste(Deepgram, "two words").await.is_err());
        assert_eq!(
            paste(Groq, "\"Bearer gsk_abc\"\n").await.unwrap().key,
            "gsk_abc"
        );
        assert_eq!(
            paste(Deepgram, "0123456789abcdef").await.unwrap().key,
            "0123456789abcdef"
        );
        assert_eq!(
            account_to_check(&keys, Groq, None, "")
                .await
                .err()
                .unwrap()
                .kind,
            ProblemKind::KeyMissing
        );
    }

    #[test]
    fn addresses_people_type() {
        for typed in [
            "localhost:1234",
            "http://localhost:1234/",
            "http://localhost:1234/v1/",
            "http://localhost:1234/v1/chat/completions",
        ] {
            assert_eq!(
                tidy_address(typed).as_deref(),
                Some("http://localhost:1234/v1"),
                "{typed}"
            );
        }
        assert_eq!(
            tidy_address("https://example.com/api/openai").as_deref(),
            Some("https://example.com/api/openai")
        );
        assert_eq!(tidy_address("file:///etc/passwd"), None);
    }

    #[tokio::test]
    async fn a_silent_local_server_does_not_hold_up_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let slow = Server::start(vec![
            Reply::json(200, r#"{"data":[]}"#).after(Duration::from_secs(5))
        ])
        .await;
        let mut writing = WritingSettings {
            provider: Some(Ollama),
            model: String::new(),
            base_url: slow.url(""),
            instructions: String::new(),
        };
        let started = std::time::Instant::now();
        let ollama = |list: Vec<Provider>| {
            list.into_iter()
                .find(|provider| provider.id == Ollama)
                .unwrap()
        };
        assert_eq!(
            ollama(everyone(&Keys::new(dir.path()), &writing).await).reachable,
            Some(false)
        );
        assert!(started.elapsed() < Duration::from_millis(1000));

        writing.base_url = Server::start(vec![Reply::json(200, r#"{"data":[]}"#)])
            .await
            .url("/v1");
        assert_eq!(
            ollama(everyone(&Keys::new(dir.path()), &writing).await).reachable,
            Some(true)
        );
    }
}
