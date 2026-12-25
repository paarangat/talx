//! A tiny HTTP server for tests: hands out prepared replies and remembers what was asked.

use parking_lot::Mutex;
use serde_json::Value;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Clone)]
pub(crate) enum Reply {
    /// Closes the connection without a word.
    Drop,
    Answer {
        status: u16,
        headers: Vec<(String, String)>,
        body: String,
        delay: Duration,
    },
}

impl Reply {
    pub fn json(status: u16, body: impl Into<String>) -> Self {
        Reply::Answer {
            status,
            headers: vec![],
            body: body.into(),
            delay: Duration::ZERO,
        }
    }
    pub fn header(mut self, name: &str, value: &str) -> Self {
        if let Reply::Answer { headers, .. } = &mut self {
            headers.push((name.into(), value.into()));
        }
        self
    }
    pub fn after(mut self, wait: Duration) -> Self {
        if let Reply::Answer { delay, .. } = &mut self {
            *delay = wait;
        }
        self
    }
}

#[derive(Clone)]
pub(crate) struct Seen {
    pub method: String,
    /// With the query.
    pub path: String,
    /// Names in lower case.
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl Seen {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }
    /// The parts of a multipart form, in order: name, headers in lower case, content.
    pub fn form(&self) -> Vec<(String, String, Vec<u8>)> {
        let boundary = format!(
            "--{}",
            self.headers["content-type"]
                .split("boundary=")
                .nth(1)
                .unwrap()
        );
        let mut parts = vec![];
        let mut rest = &self.body[boundary.len()..];
        while let Some(end) = find(rest, format!("\r\n{boundary}").as_bytes()) {
            let part = &rest[2..end];
            let split = find(part, b"\r\n\r\n").unwrap();
            let head = String::from_utf8_lossy(&part[..split]).to_ascii_lowercase();
            let name = String::from_utf8_lossy(&part[..split])
                .split("name=\"")
                .nth(1)
                .unwrap()
                .split('"')
                .next()
                .unwrap()
                .to_owned();
            parts.push((name, head, part[split + 4..].to_vec()));
            rest = &rest[end + 2 + boundary.len()..];
        }
        parts
    }
    /// All text values sent under `name`.
    pub fn values(&self, name: &str) -> Vec<String> {
        self.form()
            .into_iter()
            .filter(|(n, ..)| n == name)
            .map(|(_, _, value)| String::from_utf8(value).unwrap())
            .collect()
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len())
        .position(|window| window == needle)
}

pub(crate) struct Server {
    address: std::net::SocketAddr,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Server {
    pub async fn start(replies: Vec<Reply>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(vec![]));
        let (log, replies) = (seen.clone(), Arc::new(Mutex::new(VecDeque::from(replies))));
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, log.clone(), replies.clone()));
            }
        });
        Self { address, seen }
    }
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }
    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().clone()
    }
}

async fn serve(
    mut stream: TcpStream,
    log: Arc<Mutex<Vec<Seen>>>,
    replies: Arc<Mutex<VecDeque<Reply>>>,
) {
    while let Some(seen) = read(&mut stream).await {
        log.lock().push(seen);
        let reply = replies
            .lock()
            .pop_front()
            .unwrap_or_else(|| Reply::json(418, "{}"));
        let Reply::Answer {
            status,
            headers,
            body,
            delay,
        } = reply
        else {
            return;
        };
        tokio::time::sleep(delay).await;
        let headers: String = headers
            .iter()
            .map(|(name, value)| format!("{name}: {value}\r\n"))
            .collect();
        let answer = format!(
            "HTTP/1.1 {status} X\r\ncontent-length: {}\r\n{headers}\r\n{body}",
            body.len()
        );
        if stream.write_all(answer.as_bytes()).await.is_err() {
            return;
        }
    }
}

async fn read(stream: &mut TcpStream) -> Option<Seen> {
    let mut data = vec![];
    let head = loop {
        if let Some(head) = find(&data, b"\r\n\r\n") {
            break head;
        }
        if stream.read_buf(&mut data).await.ok()? == 0 {
            return None;
        }
    };
    let text = String::from_utf8_lossy(&data[..head]).into_owned();
    let mut lines = text.lines();
    let mut first = lines.next()?.split(' ');
    let (method, path) = (first.next()?.to_owned(), first.next()?.to_owned());
    let headers: HashMap<_, _> = lines
        .filter_map(|line| line.split_once(": "))
        .map(|(n, v)| (n.to_ascii_lowercase(), v.to_owned()))
        .collect();
    let length: usize = headers
        .get("content-length")
        .map_or(0, |length| length.parse().unwrap());
    let mut body = data.split_off(head + 4);
    while body.len() < length {
        if stream.read_buf(&mut body).await.ok()? == 0 {
            return None;
        }
    }
    Some(Seen {
        method,
        path,
        headers,
        body,
    })
}
