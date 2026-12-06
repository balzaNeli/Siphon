#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, Method, Response, StatusCode};
use axum::routing::any;
use axum::Router;
use serde::Deserialize;
use tokio::net::TcpListener;
use url::Url;

pub static FILE: LazyLock<Vec<u8>> =
    LazyLock::new(|| (0..2 * 1024 * 1024).map(|i| (i % 251) as u8).collect());

pub static DIFFERENT: LazyLock<Vec<u8>> =
    LazyLock::new(|| FILE.iter().rev().copied().take(FILE.len() / 2).collect());

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedRequest {
    pub method: String,
    pub path: String,
    pub range: Option<(u64, u64)>,
}

#[derive(Clone, Default)]
pub struct Log {
    entries: Arc<Mutex<Vec<LoggedRequest>>>,
    changed: Arc<AtomicBool>,
    flaky: Arc<AtomicUsize>,
    token_hits: Arc<AtomicUsize>,
    stall_hits: Arc<AtomicUsize>,
    flaky_plain: Arc<AtomicUsize>,
}

impl Log {
    pub fn requests(&self) -> Vec<LoggedRequest> {
        self.entries.lock().unwrap().clone()
    }

    pub fn set_changed(&self, value: bool) {
        self.changed.store(value, Ordering::SeqCst);
    }

    fn is_changed(&self) -> bool {
        self.changed.load(Ordering::SeqCst)
    }

    fn should_drop(&self) -> bool {
        self.flaky.fetch_add(1, Ordering::SeqCst) < 2
    }
}

pub struct TestServer {
    base: Url,
    log: Log,
}

impl TestServer {
    pub async fn spawn() -> Self {
        let log = Log::default();
        let app = Router::new()
            .route("/file.bin", any(file))
            .route("/no-head", any(no_head))
            .route("/no-range", any(no_range))
            .route("/redirect", any(redirect))
            .route("/disposition", any(disposition))
            .route("/slow", any(slow))
            .route("/slow-range", any(slow_range))
            .route("/changed", any(changed))
            .route("/flaky", any(flaky))
            .route("/token", any(token))
            .route("/stall", any(stall))
            .route("/bad-range", any(bad_range))
            .route("/flaky-no-range", any(flaky_no_range))
            .route("/head-no-accept", any(head_no_accept))
            .route("/page", any(page))
            .with_state(log.clone());
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        Self {
            base: Url::parse(&format!("http://{addr}")).unwrap(),
            log,
        }
    }

    pub fn url(&self, path: &str) -> Url {
        self.base.join(path).unwrap()
    }

    pub fn requests(&self) -> Vec<LoggedRequest> {
        self.log.requests()
    }

    pub fn set_changed(&self, value: bool) {
        self.log.set_changed(value);
    }
}

fn record(log: &Log, method: &Method, path: &str, headers: &HeaderMap) {
    log.entries.lock().unwrap().push(LoggedRequest {
        method: method.to_string(),
        path: path.to_string(),
        range: parse_range(headers, FILE.len() as u64),
    });
}

fn parse_range(headers: &HeaderMap, total: u64) -> Option<(u64, u64)> {
    let spec = headers
        .get(header::RANGE)?
        .to_str()
        .ok()?
        .strip_prefix("bytes=")?;
    let (start, end) = spec.split_once('-')?;
    let start = start.parse().ok()?;
    let end = if end.is_empty() {
        total.saturating_sub(1)
    } else {
        end.parse().ok()?
    };
    Some((start, end))
}

fn head_headers(total: u64, accept_ranges: bool, etag: Option<&str>) -> Response<Body> {
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_LENGTH, total.to_string());
    if accept_ranges {
        builder = builder.header(header::ACCEPT_RANGES, "bytes");
    }
    if let Some(etag) = etag {
        builder = builder.header(header::ETAG, etag);
    }
    builder.body(Body::empty()).unwrap()
}

fn full(accept_ranges: bool) -> Response<Body> {
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_LENGTH, FILE.len().to_string());
    if accept_ranges {
        builder = builder.header(header::ACCEPT_RANGES, "bytes");
    }
    builder.body(Body::from(FILE.clone())).unwrap()
}

fn with_range(start: u64, end: u64) -> Response<Body> {
    let total = FILE.len() as u64;
    let end = end.min(total - 1);
    if start > end {
        return Response::builder()
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .body(Body::empty())
            .unwrap();
    }
    let body = FILE[start as usize..=end as usize].to_vec();
    Response::builder()
        .status(StatusCode::PARTIAL_CONTENT)
        .header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total}"),
        )
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, body.len().to_string())
        .body(Body::from(body))
        .unwrap()
}

fn slow_stream(
    data: Vec<u8>,
    delay: Duration,
    slow_all: bool,
) -> impl futures_util::Stream<Item = Result<Bytes, std::io::Error>> {
    futures_util::stream::unfold((data, 0usize), move |(data, offset)| async move {
        if offset >= data.len() {
            return None;
        }
        if slow_all {
            tokio::time::sleep(delay).await;
        }
        let end = (offset + 64 * 1024).min(data.len());
        let chunk = Bytes::copy_from_slice(&data[offset..end]);
        Some((Ok::<_, std::io::Error>(chunk), (data, end)))
    })
}

async fn file(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/file.bin", &headers);
    if method == Method::HEAD {
        return head_headers(FILE.len() as u64, true, Some("\"v1\""));
    }
    match parse_range(&headers, FILE.len() as u64) {
        Some((start, end)) => with_range(start, end),
        None => full(true),
    }
}

async fn no_head(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/no-head", &headers);
    if method == Method::HEAD {
        return Response::builder()
            .status(StatusCode::METHOD_NOT_ALLOWED)
            .body(Body::empty())
            .unwrap();
    }
    match parse_range(&headers, FILE.len() as u64) {
        Some((start, end)) => with_range(start, end),
        None => full(true),
    }
}

async fn no_range(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/no-range", &headers);
    if method == Method::HEAD {
        head_headers(FILE.len() as u64, false, None)
    } else {
        full(false)
    }
}

async fn redirect(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/redirect", &headers);
    Response::builder()
        .status(StatusCode::FOUND)
        .header(header::LOCATION, "/file.bin")
        .body(Body::empty())
        .unwrap()
}

async fn disposition(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/disposition", &headers);
    let builder = Response::builder()
        .status(StatusCode::OK)
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename*=UTF-8''Relat%C3%B3rio%20final.pdf",
        )
        .header(header::CONTENT_LENGTH, FILE.len().to_string());
    if method == Method::HEAD {
        builder.body(Body::empty()).unwrap()
    } else {
        builder.body(Body::from(FILE.clone())).unwrap()
    }
}

#[derive(Deserialize)]
struct SlowParams {
    delay_ms: Option<u64>,
}

async fn slow(
    State(log): State<Log>,
    method: Method,
    headers: HeaderMap,
    Query(params): Query<SlowParams>,
) -> Response<Body> {
    record(&log, &method, "/slow", &headers);
    let range = parse_range(&headers, FILE.len() as u64);
    let total = FILE.len() as u64;
    let (start, end) = range.unwrap_or((0, total - 1));
    let start = start.min(total - 1) as usize;
    let end = end.min(total - 1) as usize;
    let data = FILE[start..=end].to_vec();
    let body_len = data.len();
    let delay = Duration::from_millis(params.delay_ms.unwrap_or(50));

    if method == Method::HEAD {
        return head_headers(body_len as u64, true, None);
    }

    let stream = slow_stream(data, delay, true);
    let status = if range.is_some() {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_LENGTH, body_len.to_string())
        .header(header::ACCEPT_RANGES, "bytes");
    if range.is_some() {
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total}"),
        );
    }
    builder.body(Body::from_stream(stream)).unwrap()
}

#[derive(Deserialize)]
struct SlowRangeParams {
    slow_ms: Option<u64>,
}

async fn slow_range(
    State(log): State<Log>,
    method: Method,
    headers: HeaderMap,
    Query(params): Query<SlowRangeParams>,
) -> Response<Body> {
    record(&log, &method, "/slow-range", &headers);
    let range = parse_range(&headers, FILE.len() as u64);
    let total = FILE.len() as u64;
    let (start, end) = range.unwrap_or((0, total - 1));
    let start = start.min(total - 1) as usize;
    let end = end.min(total - 1) as usize;
    let data = FILE[start..=end].to_vec();
    let body_len = data.len();
    let delay = Duration::from_millis(params.slow_ms.unwrap_or(50));
    let slow_all = start == 0;

    if method == Method::HEAD {
        return head_headers(body_len as u64, true, None);
    }

    let stream = slow_stream(data, delay, slow_all);
    let status = if range.is_some() {
        StatusCode::PARTIAL_CONTENT
    } else {
        StatusCode::OK
    };
    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_LENGTH, body_len.to_string())
        .header(header::ACCEPT_RANGES, "bytes");
    if range.is_some() {
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total}"),
        );
    }
    builder.body(Body::from_stream(stream)).unwrap()
}

async fn changed(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/changed", &headers);
    let data = if log.is_changed() {
        DIFFERENT.clone()
    } else {
        FILE.clone()
    };
    let etag = if log.is_changed() { "\"v2\"" } else { "\"v1\"" };
    let total = data.len() as u64;
    let range = parse_range(&headers, total);

    if method == Method::HEAD {
        return head_headers(total, true, Some(etag));
    }

    let if_range = headers
        .get(header::IF_RANGE)
        .and_then(|value| value.to_str().ok());
    let honor_range = range.is_some() && if_range.is_none_or(|validator| validator == etag);
    let (start, end) = if honor_range {
        range.unwrap()
    } else {
        (0, total - 1)
    };
    let start = start.min(total - 1) as usize;
    let end = end.min(total - 1) as usize;
    let payload = data[start..=end].to_vec();
    let body_len = payload.len();

    let stream = slow_stream(payload, Duration::from_millis(20), true);
    let mut builder = Response::builder()
        .status(if honor_range {
            StatusCode::PARTIAL_CONTENT
        } else {
            StatusCode::OK
        })
        .header(header::CONTENT_LENGTH, body_len.to_string())
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::ETAG, etag);
    if honor_range {
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total}"),
        );
    }
    builder.body(Body::from_stream(stream)).unwrap()
}

#[derive(Deserialize)]
struct TokenParams {
    token: Option<String>,
}

async fn token(
    State(log): State<Log>,
    method: Method,
    headers: HeaderMap,
    Query(params): Query<TokenParams>,
) -> Response<Body> {
    let token = params.token.as_deref().unwrap_or("");
    log.entries.lock().unwrap().push(LoggedRequest {
        method: method.to_string(),
        path: format!("/token?token={token}"),
        range: parse_range(&headers, FILE.len() as u64),
    });

    let total = FILE.len() as u64;
    let range = parse_range(&headers, total);
    if method == Method::HEAD {
        return head_headers(total, true, None);
    }

    if token != "novo" {
        let hits = log.token_hits.fetch_add(1, Ordering::SeqCst);
        if hits > 0 {
            return Response::builder()
                .status(StatusCode::FORBIDDEN)
                .body(Body::empty())
                .unwrap();
        }
        // primeira requisição: entrega só 256 KiB e encerra normalmente
        let (start, end) = range.unwrap_or((0, total - 1));
        let start = start.min(total - 1);
        let end = end.min(total - 1).min(start + 256 * 1024 - 1);
        let payload = FILE[start as usize..=end as usize].to_vec();
        let mut builder = Response::builder()
            .status(if range.is_some() {
                StatusCode::PARTIAL_CONTENT
            } else {
                StatusCode::OK
            })
            .header(header::CONTENT_LENGTH, payload.len().to_string())
            .header(header::ACCEPT_RANGES, "bytes");
        if range.is_some() {
            builder = builder.header(
                header::CONTENT_RANGE,
                format!("bytes {start}-{end}/{total}"),
            );
        }
        return builder.body(Body::from(payload)).unwrap();
    }

    let (start, end) = range.unwrap_or((0, total - 1));
    let start = start.min(total - 1);
    let end = end.min(total - 1);
    let payload = FILE[start as usize..=end as usize].to_vec();
    let mut builder = Response::builder()
        .status(if range.is_some() {
            StatusCode::PARTIAL_CONTENT
        } else {
            StatusCode::OK
        })
        .header(header::CONTENT_LENGTH, payload.len().to_string())
        .header(header::ACCEPT_RANGES, "bytes");
    if range.is_some() {
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total}"),
        );
    }
    builder.body(Body::from(payload)).unwrap()
}

async fn flaky(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/flaky", &headers);
    let total = FILE.len() as u64;
    let range = parse_range(&headers, total);
    let (start, end) = range.unwrap_or((0, total - 1));
    let start = start.min(total - 1) as usize;
    let end = end.min(total - 1) as usize;
    let payload = FILE[start..=end].to_vec();
    let body_len = payload.len() as u64;

    if method == Method::HEAD {
        return head_headers(total, true, None);
    }

    let mut builder = Response::builder()
        .status(if range.is_some() {
            StatusCode::PARTIAL_CONTENT
        } else {
            StatusCode::OK
        })
        .header(header::CONTENT_LENGTH, body_len.to_string())
        .header(header::ACCEPT_RANGES, "bytes");
    if range.is_some() {
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total}"),
        );
    }

    if log.should_drop() {
        let cut = payload.len().min(8192);
        let stream = futures_util::stream::iter(vec![
            Ok::<_, std::io::Error>(Bytes::copy_from_slice(&payload[..cut])),
            Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionReset,
                "flaky connection",
            )),
        ]);
        return builder.body(Body::from_stream(stream)).unwrap();
    }

    builder.body(Body::from(payload)).unwrap()
}

/// First GET sends 64 KiB and then goes silent forever; later requests behave.
async fn stall(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/stall", &headers);
    let total = FILE.len() as u64;
    if method == Method::HEAD {
        return head_headers(total, true, None);
    }
    let range = parse_range(&headers, total);
    if log.stall_hits.fetch_add(1, Ordering::SeqCst) == 0 {
        let first = Bytes::copy_from_slice(&FILE[..64 * 1024]);
        let stream = futures_util::stream::unfold(0u8, move |step| {
            let first = first.clone();
            async move {
                if step == 0 {
                    Some((Ok::<_, std::io::Error>(first), 1))
                } else {
                    tokio::time::sleep(Duration::from_secs(3600)).await;
                    None
                }
            }
        });
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_LENGTH, total.to_string())
            .header(header::ACCEPT_RANGES, "bytes")
            .body(Body::from_stream(stream))
            .unwrap();
    }
    match range {
        Some((start, end)) => with_range(start, end),
        None => full(true),
    }
}

/// Answers every range request with the bytes from offset 0.
async fn bad_range(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/bad-range", &headers);
    let total = FILE.len() as u64;
    if method == Method::HEAD {
        return head_headers(total, true, None);
    }
    match parse_range(&headers, total) {
        Some((start, end)) => {
            let len = end.min(total - 1) - start + 1;
            let body = FILE[..len as usize].to_vec();
            Response::builder()
                .status(StatusCode::PARTIAL_CONTENT)
                .header(
                    header::CONTENT_RANGE,
                    format!("bytes 0-{}/{total}", len - 1),
                )
                .header(header::CONTENT_LENGTH, len.to_string())
                .body(Body::from(body))
                .unwrap()
        }
        None => full(true),
    }
}

/// No range support and the first two connections drop mid-stream.
async fn flaky_no_range(
    State(log): State<Log>,
    method: Method,
    headers: HeaderMap,
) -> Response<Body> {
    record(&log, &method, "/flaky-no-range", &headers);
    let total = FILE.len() as u64;
    if method == Method::HEAD {
        return head_headers(total, false, None);
    }
    if log.flaky_plain.fetch_add(1, Ordering::SeqCst) < 2 {
        let stream = futures_util::stream::iter(vec![
            Ok::<_, std::io::Error>(Bytes::copy_from_slice(&FILE[..8192])),
            Err(std::io::Error::new(
                std::io::ErrorKind::ConnectionReset,
                "drop",
            )),
        ]);
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_LENGTH, total.to_string())
            .body(Body::from_stream(stream))
            .unwrap();
    }
    full(false)
}

/// HEAD omits Accept-Ranges although ranged GETs work.
async fn head_no_accept(
    State(log): State<Log>,
    method: Method,
    headers: HeaderMap,
) -> Response<Body> {
    record(&log, &method, "/head-no-accept", &headers);
    let total = FILE.len() as u64;
    if method == Method::HEAD {
        return head_headers(total, false, None);
    }
    match parse_range(&headers, total) {
        Some((start, end)) => with_range(start, end),
        None => full(false),
    }
}

pub const PAGE: &str = "<!doctype html><title>video</title>";

async fn page(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/page", &headers);
    let builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .header(header::CONTENT_LENGTH, PAGE.len().to_string());
    if method == Method::HEAD {
        builder.body(Body::empty()).unwrap()
    } else {
        builder.body(Body::from(PAGE)).unwrap()
    }
}
