use axum::body::{Body, Bytes};
use axum::http::HeaderMap;
use axum::http::header::CONTENT_LENGTH;
use axum::response::Response;
use chrono::{SecondsFormat, Utc};
use http_body::{Body as _, Frame, SizeHint};
use serde::Serialize;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::OnceLock;
use std::task::{Context, Poll};
use std::time::Instant;
use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc::{self, UnboundedSender};

const FILE: &str = "analytics.jsonl";

#[derive(Serialize)]
pub struct Record {
    time: String,
    sha1: String,
    pub pack: Option<String>,
    pub pack_uuid: Option<String>,
    status: u16,
    bytes: u64,
    complete: bool,
    duration_ms: u128,
    ip: String,
    player: Option<String>,
    player_uuid: Option<String>,
    version: Option<String>,
    user_agent: Option<String>,
    #[serde(skip)]
    start: Instant,
}

impl Record {
    pub fn new(sha1: &str, addr: SocketAddr, headers: &HeaderMap, ip_header: &str) -> Self {
        let header = |name: &str| {
            headers
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(String::from)
        };
        Record {
            time: Utc::now().to_rfc3339_opts(SecondsFormat::Nanos, true),
            sha1: sha1.into(),
            pack: None,
            pack_uuid: None,
            status: 0,
            bytes: 0,
            complete: false,
            duration_ms: 0,

            ip: client_ip(addr, headers, ip_header).to_string(),
            player: header("x-minecraft-username"),
            player_uuid: header("x-minecraft-uuid"),
            version: header("x-minecraft-version"),
            user_agent: header("user-agent"),
            start: Instant::now(),
        }
    }
}

fn client_ip(addr: SocketAddr, headers: &HeaderMap, ip_header: &str) -> IpAddr {
    if ip_header.is_empty() {
        return addr.ip();
    }

    headers
        .get(ip_header)
        .and_then(|v| v.to_str().ok()?.rsplit(',').next()?.trim().parse().ok())
        .unwrap_or(addr.ip())
}

pub fn track(mut record: Record, response: Response) -> Response {
    record.status = response.status().as_u16();
    let expected = response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse().ok());
    response.map(|inner| {
        record.complete = inner.is_end_stream();
        Body::new(Tracked {
            inner,
            record,
            expected,
        })
    })
}

struct Tracked {
    inner: Body,
    record: Record,
    expected: Option<u64>,
}

impl http_body::Body for Tracked {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        let poll = Pin::new(&mut self.inner).poll_frame(cx);
        match &poll {
            Poll::Ready(Some(Ok(frame))) => {
                self.record.bytes += frame.data_ref().map_or(0, |d| d.len() as u64);
                self.record.complete =
                    self.inner.is_end_stream() || self.expected == Some(self.record.bytes);
            }
            Poll::Ready(None) => self.record.complete = true,
            _ => {}
        }
        poll
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

impl Drop for Tracked {
    fn drop(&mut self) {
        self.record.duration_ms = self.record.start.elapsed().as_millis();
        let mut line = serde_json::to_string(&self.record).expect("record serializes");
        line.push('\n');

        if let Some(tx) = WRITER.get()
            && tx.send(line).is_err()
        {
            tracing::error!("Analytics writer stopped, record lost");
        }
    }
}

pub fn read_records() -> Vec<serde_json::Value> {
    match std::fs::read_to_string(FILE) {
        Ok(text) => text
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => {
            tracing::error!("Failed to read {FILE}: {e}");
            Vec::new()
        }
    }
}

static WRITER: OnceLock<UnboundedSender<String>> = OnceLock::new();

pub fn start() {
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    WRITER.set(tx).expect("analytics started twice");
    tokio::spawn(async move {
        let mut file = match OpenOptions::new()
            .create(true)
            .append(true)
            .open(FILE)
            .await
        {
            Ok(file) => file,
            Err(e) => return tracing::error!("Failed to open {FILE}: {e}"),
        };
        while let Some(line) = rx.recv().await {
            let result = async {
                file.write_all(line.as_bytes()).await?;
                file.flush().await
            };

            if let Err(e) = result.await {
                tracing::error!("Failed to write analytics to {FILE}: {e}");
            }
        }
    });
}
