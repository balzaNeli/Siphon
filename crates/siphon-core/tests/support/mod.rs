#![allow(dead_code)]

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedRequest {
    pub method: String,
    pub path: String,
    pub range: Option<(u64, u64)>,
}

#[derive(Clone, Default)]
pub struct Log(Arc<Mutex<Vec<LoggedRequest>>>);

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
        self.log.0.lock().unwrap().clone()
    }
}

fn record(log: &Log, method: &Method, path: &str, headers: &HeaderMap) {
    log.0.lock().unwrap().push(LoggedRequest {
        method: method.to_string(),
        path: path.to_string(),
        range: parse_range(headers),
    });
}

fn parse_range(headers: &HeaderMap) -> Option<(u64, u64)> {
    let spec = headers
        .get(header::RANGE)?
        .to_str()
        .ok()?
        .strip_prefix("bytes=")?;
    let (start, end) = spec.split_once('-')?;
    let start = start.parse().ok()?;
    let end = if end.is_empty() {
        FILE.len() as u64 - 1
    } else {
        end.parse().ok()?
    };
    Some((start, end))
}

fn head_headers(accept_ranges: bool) -> Response<Body> {
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_LENGTH, FILE.len().to_string());
    if accept_ranges {
        builder = builder.header(header::ACCEPT_RANGES, "bytes");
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

async fn file(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/file.bin", &headers);
    if method == Method::HEAD {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_LENGTH, FILE.len().to_string())
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::ETAG, "\"v1\"")
            .body(Body::empty())
            .unwrap();
    }
    match parse_range(&headers) {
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
    match parse_range(&headers) {
        Some((start, end)) => with_range(start, end),
        None => full(true),
    }
}

async fn no_range(State(log): State<Log>, method: Method, headers: HeaderMap) -> Response<Body> {
    record(&log, &method, "/no-range", &headers);
    if method == Method::HEAD {
        head_headers(false)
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
    let range = parse_range(&headers);
    let total = FILE.len() as u64;
    let (start, end) = range.unwrap_or((0, total - 1));
    let start = start.min(total - 1) as usize;
    let end = end.min(total - 1) as usize;
    let data = FILE[start..=end].to_vec();
    let body_len = data.len();
    let delay = Duration::from_millis(params.delay_ms.unwrap_or(50));

    if method == Method::HEAD {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_LENGTH, data.len().to_string())
            .header(header::ACCEPT_RANGES, "bytes")
            .body(Body::empty())
            .unwrap();
    }

    let stream = futures_util::stream::unfold((data, 0usize), move |(data, offset)| async move {
        if offset >= data.len() {
            return None;
        }
        tokio::time::sleep(delay).await;
        let end = (offset + 64 * 1024).min(data.len());
        let chunk = Bytes::copy_from_slice(&data[offset..end]);
        Some((Ok::<_, std::io::Error>(chunk), (data, end)))
    });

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
    let range = parse_range(&headers);
    let total = FILE.len() as u64;
    let (start, end) = range.unwrap_or((0, total - 1));
    let start = start.min(total - 1) as usize;
    let end = end.min(total - 1) as usize;
    let data = FILE[start..=end].to_vec();
    let body_len = data.len();
    let delay = Duration::from_millis(params.slow_ms.unwrap_or(50));
    let slow = start == 0;

    if method == Method::HEAD {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_LENGTH, body_len.to_string())
            .header(header::ACCEPT_RANGES, "bytes")
            .body(Body::empty())
            .unwrap();
    }

    let stream = futures_util::stream::unfold((data, 0usize), move |(data, offset)| async move {
        if offset >= data.len() {
            return None;
        }
        if slow {
            tokio::time::sleep(delay).await;
        }
        let end = (offset + 64 * 1024).min(data.len());
        let chunk = Bytes::copy_from_slice(&data[offset..end]);
        Some((Ok::<_, std::io::Error>(chunk), (data, end)))
    });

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
