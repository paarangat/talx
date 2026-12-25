//! Talking to providers: one shared connection pool, one retry, and errors in words a person can
//! act on. What a provider writes in an error never leaves this file, because it may repeat what
//! somebody said.

use crate::{problem, Result};
use reqwest::{Client, RequestBuilder, Response, Url};
use serde_json::Value;
use std::sync::OnceLock;
use std::time::Duration;
use talx_core::{Problem, ProblemKind};

#[cfg(test)]
pub(crate) mod test_server;

const CONNECT: Duration = Duration::from_secs(5);
/// Waiting longer than this for a second try is worse than saying what is wrong.
const LONGEST_WAIT: Duration = Duration::from_secs(3);

/// A client that is made once, so that connections stay open between dictations. HTTP/1.1 only,
/// because a WebSocket cannot start on an HTTP/2 connection.
fn build(local: bool) -> Option<Client> {
    let mut builder = Client::builder()
        .http1_only()
        .connect_timeout(CONNECT)
        .pool_idle_timeout(Duration::from_secs(90))
        .user_agent("desktop-dictation/1.0");
    if local {
        builder = builder.no_proxy();
    }
    builder
        .build()
        .map_err(|error| log::error!("no secure connections: {error}"))
        .ok()
}

/// The shared client for `url`. Servers on this computer are never reached through a proxy.
pub(crate) fn client(url: &str) -> Result<&'static Client> {
    static CLOUD: OnceLock<Option<Client>> = OnceLock::new();
    static LOCAL: OnceLock<Option<Client>> = OnceLock::new();
    let local = is_local(url);
    let client = if local { &LOCAL } else { &CLOUD }.get_or_init(|| build(local));
    client.as_ref().ok_or_else(|| {
        problem(
            ProblemKind::Unknown,
            "Talx could not set up a secure connection on this computer.",
        )
    })
}

pub(crate) fn is_local(url: &str) -> bool {
    let Ok(url) = Url::parse(url) else {
        return false;
    };
    let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
    host == "localhost"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// Time to wait for a recording: enough for a slow upload, short enough to give up on a dictation.
pub(crate) fn patience(audio_seconds: f32) -> Duration {
    Duration::from_secs_f32((15.0 + audio_seconds * 0.5).min(600.0))
}

pub(crate) enum Failure {
    /// The provider answered, but not with what we asked for.
    Refused {
        status: u16,
        body: String,
    },
    Problem(Problem),
}

impl Failure {
    pub(crate) fn into_problem(self, name: &str) -> Problem {
        match self {
            Failure::Refused { status, body } => explain(name, status, &body),
            Failure::Problem(problem) => problem,
        }
    }
}

/// Sends a request and reads the JSON answer. `build` runs again for the second try. `limit` covers
/// everything, including that second try.
pub(crate) async fn exchange(
    name: &str,
    limit: Duration,
    build: impl Fn() -> Result<RequestBuilder>,
) -> std::result::Result<Value, Failure> {
    let body = match tokio::time::timeout(limit, answer(name, build)).await {
        Ok(answer) => answer?,
        Err(_) => return Err(Failure::Problem(too_slow(name))),
    };
    serde_json::from_slice(&body).map_err(|_| Failure::Problem(unreadable(name)))
}

/// [`exchange`] for callers that have no use for the details of a refusal.
pub(crate) async fn ask(
    name: &str,
    limit: Duration,
    build: impl Fn() -> Result<RequestBuilder>,
) -> Result<Value> {
    exchange(name, limit, build)
        .await
        .map_err(|failure| failure.into_problem(name))
}

pub(crate) fn unreadable(name: &str) -> Problem {
    problem(
        ProblemKind::Unknown,
        format!("{name} sent an answer Talx could not read. Try again."),
    )
}

pub(crate) fn too_slow(name: &str) -> Problem {
    problem(
        ProblemKind::TimedOut,
        format!("{name} took too long to answer. Try again."),
    )
}

async fn answer(
    name: &str,
    build: impl Fn() -> Result<RequestBuilder>,
) -> std::result::Result<Vec<u8>, Failure> {
    let mut second_try = false;
    loop {
        let sent = async {
            let response = build()
                .map_err(Sent::Problem)?
                .send()
                .await
                .map_err(Sent::Broken)?;
            let (status, wait) = (response.status().as_u16(), retry_after(&response));
            Ok::<_, Sent>((status, wait, response.bytes().await.map_err(Sent::Broken)?))
        };
        let wait = match sent.await {
            Ok((200..=299, _, body)) => return Ok(body.into()),
            Ok((status, wait, body)) => {
                // Too many requests without a time to wait means the allowance is gone.
                let wait = wait.or((status != 429).then_some(Duration::from_millis(300)));
                match wait {
                    Some(wait)
                        if !second_try
                            && (status == 429 || status >= 500)
                            && wait < LONGEST_WAIT =>
                    {
                        wait
                    }
                    _ => {
                        let body = String::from_utf8_lossy(&body).into_owned();
                        log::warn!("{name} answered {status} {}", code(&body));
                        return Err(Failure::Refused { status, body });
                    }
                }
            }
            Err(Sent::Problem(problem)) => return Err(Failure::Problem(problem)),
            // A kept-open connection may have been closed by the other side in the meantime.
            Err(Sent::Broken(error))
                if !second_try && !error.is_timeout() && !error.is_builder() =>
            {
                Duration::from_millis(200)
            }
            Err(Sent::Broken(error)) => return Err(Failure::Problem(broken(name, &error))),
        };
        second_try = true;
        tokio::time::sleep(wait).await;
    }
}

enum Sent {
    Problem(Problem),
    Broken(reqwest::Error),
}

fn retry_after(response: &Response) -> Option<Duration> {
    let seconds: f32 = response
        .headers()
        .get("retry-after")?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Duration::try_from_secs_f32(seconds).ok()
}

/// A request that got no answer at all.
pub(crate) fn broken(name: &str, error: &reqwest::Error) -> Problem {
    // The address may hold words from the dictionary, so it is not logged.
    log::warn!(
        "{name}: no answer (connect {}, timeout {})",
        error.is_connect(),
        error.is_timeout()
    );
    if error.is_builder() {
        return refused_key(name);
    }
    if error.url().is_some_and(|url| is_local(url.as_str())) && error.is_connect() {
        return problem(
            ProblemKind::Offline,
            format!("{name} is not running. Start it and try again."),
        );
    }
    if error.is_timeout() && !error.is_connect() {
        return too_slow(name);
    }
    problem(
        ProblemKind::Offline,
        format!("Talx could not reach {name}. Check your internet connection and try again."),
    )
}

pub(crate) fn refused_key(name: &str) -> Problem {
    problem(
        ProblemKind::KeyRejected,
        format!("{name} did not accept this key."),
    )
}

/// Turns a refusal into a sentence. The body is only searched for the provider's own fixed words.
pub(crate) fn explain(name: &str, status: u16, body: &str) -> Problem {
    let body = body.to_ascii_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| body.contains(word));
    let bad_key = says(&["api_key_invalid", "api key not valid", "invalid_api_key"]);
    let no_model = says(&[
        "model_not_found",
        "model_decommissioned",
        "model_not_available",
        "decommissioned",
        "model not found",
        "no endpoints found",
    ]);
    let too_long = says(&[
        "context_length",
        "prompt_too_long",
        "too large for model",
        "max_duration",
    ]);

    let (kind, sentence) = match status {
        400 | 403 if says(&["unsupported_country", "location is not supported"]) => (ProblemKind::Unknown, format!("{name} is not available in your country. Choose another engine.")),
        400 | 401 | 403 if bad_key => return refused_key(name),
        402 => (ProblemKind::QuotaReached, no_credit(name)),
        401 | 403 if says(&["quota", "credit", "budget"]) => (ProblemKind::QuotaReached, no_credit(name)),
        401 | 403 if says(&["permission", "scope"]) => (ProblemKind::KeyRejected, format!("This {name} key is not allowed to do this. Check its permissions on their site.")),
        401 | 403 => return refused_key(name),
        413 | 400 | 429 if status == 413 || too_long => (ProblemKind::Unknown, format!("This is too long for {name}. Try a shorter piece, or choose another engine.")),
        429 if says(&["per day", "perday", "per-day", "(rpd)", "(tpd)", "(asd)", "daily"]) => {
            (ProblemKind::QuotaReached, format!("{name} says you have used up today's free limit. Try again tomorrow, or choose another engine."))
        }
        429 if says(&["insufficient_quota", "credit", "balance", "budget"]) => (ProblemKind::QuotaReached, no_credit(name)),
        429 => (ProblemKind::QuotaReached, format!("{name} is getting too many requests from you. Wait a minute and try again.")),
        400 | 404 | 410 | 422 if no_model || (status == 404 && says(&["model"])) => {
            (ProblemKind::ModelMissing, format!("{name} does not have this model. Choose another one in settings."))
        }
        408 | 504 => return too_slow(name),
        500..=599 => (ProblemKind::Unknown, format!("{name} has trouble right now. Try again in a moment, or choose another engine.")),
        _ => (ProblemKind::Unknown, format!("{name} could not work with this. Try again, or choose another engine.")),
    };
    problem(kind, sentence)
}

fn no_credit(name: &str) -> String {
    format!("Your {name} credit is used up. Add credit on their site, or choose another engine.")
}

/// The short machine-readable reason in an error, for the log. Sentences are left out on purpose.
fn code(body: &str) -> String {
    let Ok(body) = serde_json::from_str::<Value>(body) else {
        return String::new();
    };
    [
        "/error/code",
        "/error/type",
        "/error/status",
        "/detail/status",
        "/err_code",
        "/category",
        "/error_type",
    ]
    .iter()
    .filter_map(|place| body.pointer(place)?.as_str())
    .find(|code| {
        code.len() <= 60
            && code
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
    })
    .unwrap_or_default()
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::test_server::{Reply, Server};
    use super::*;

    async fn get(server: &Server, limit: Duration) -> Result<Value> {
        let url = server.url("/thing");
        ask("Groq", limit, || Ok(client(&url)?.get(&url))).await
    }
    const LONG: Duration = Duration::from_secs(10);

    #[tokio::test]
    async fn one_retry_when_the_connection_drops_or_the_provider_stumbles() {
        for first in [
            Reply::Drop,
            Reply::json(503, "{}"),
            Reply::json(429, "{}").header("retry-after", "0.1"),
        ] {
            let server = Server::start(vec![first, Reply::json(200, r#"{"fine":true}"#)]).await;
            assert_eq!(get(&server, LONG).await.unwrap()["fine"], true);
        }
        let server = Server::start(vec![
            Reply::json(500, "{}"),
            Reply::json(500, "{}"),
            Reply::json(200, "{}"),
        ])
        .await;
        assert!(get(&server, LONG).await.is_err());
        assert_eq!(server.seen().len(), 2);
    }

    #[tokio::test]
    async fn no_retry_when_waiting_would_not_help() {
        for refusal in [
            Reply::json(429, "{}"),
            Reply::json(429, "{}").header("retry-after", "40"),
            Reply::json(401, "{}"),
        ] {
            let server = Server::start(vec![refusal, Reply::json(200, "{}")]).await;
            assert!(get(&server, LONG).await.is_err());
            assert_eq!(server.seen().len(), 1);
        }
    }

    #[tokio::test]
    async fn gives_up_in_time_and_says_so() {
        let server =
            Server::start(vec![Reply::json(200, "{}").after(Duration::from_secs(30))]).await;
        let problem = get(&server, Duration::from_millis(150)).await.unwrap_err();
        assert_eq!(problem.kind, ProblemKind::TimedOut);
        assert_eq!(problem.message, "Groq took too long to answer. Try again.");
    }

    #[test]
    fn refusals_become_sentences_without_the_providers_words() {
        let secret = "my private dictation";
        let cases = [
            (
                401,
                r#"{"error":{"message":"Invalid API Key","code":"invalid_api_key"}}"#,
                ProblemKind::KeyRejected,
                "did not accept this key",
            ),
            (
                400,
                r#"{"error":{"message":"API key not valid.","status":"INVALID_ARGUMENT"}}"#,
                ProblemKind::KeyRejected,
                "did not accept this key",
            ),
            (
                401,
                r#"{"detail":{"status":"quota_exceeded"}}"#,
                ProblemKind::QuotaReached,
                "credit is used up",
            ),
            (
                401,
                r#"{"detail":{"status":"missing_permissions"}}"#,
                ProblemKind::KeyRejected,
                "not allowed",
            ),
            (402, "{}", ProblemKind::QuotaReached, "credit is used up"),
            (
                429,
                r#"{"error":{"message":"Rate limit reached on requests per day (RPD): Limit 100"}}"#,
                ProblemKind::QuotaReached,
                "today's free limit",
            ),
            (
                429,
                r#"{"error":{"code":"insufficient_quota"}}"#,
                ProblemKind::QuotaReached,
                "credit is used up",
            ),
            (
                429,
                r#"{"error":{"message":"requests per minute (RPM)"}}"#,
                ProblemKind::QuotaReached,
                "Wait a minute",
            ),
            (
                404,
                r#"{"error":{"code":"model_not_found"}}"#,
                ProblemKind::ModelMissing,
                "does not have this model",
            ),
            (
                400,
                r#"{"error":{"code":"model_decommissioned"}}"#,
                ProblemKind::ModelMissing,
                "does not have this model",
            ),
            (413, "", ProblemKind::Unknown, "too long"),
            (504, "", ProblemKind::TimedOut, "too long to answer"),
            (503, "<html>", ProblemKind::Unknown, "has trouble right now"),
        ];
        for (status, body, kind, part) in cases {
            let problem = explain("Groq", status, &format!("{body}{secret}"));
            assert_eq!(problem.kind, kind, "{status} {body}");
            assert!(
                problem.message.contains(part),
                "{status} {body}: {}",
                problem.message
            );
            assert!(!problem.message.contains(secret));
        }
        assert_eq!(
            code(r#"{"error":{"code":"you said: my private dictation","type":"bad_request"}}"#),
            "bad_request"
        );
    }

    #[test]
    fn knows_this_computer() {
        for url in [
            "http://localhost:11434/v1",
            "http://127.0.0.1:1/",
            "http://[::1]:80/",
        ] {
            assert!(is_local(url), "{url}");
        }
        assert!(!is_local("https://localhost.example.com/v1"));
    }
}
