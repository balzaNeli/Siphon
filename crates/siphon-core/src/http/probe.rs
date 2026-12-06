use std::time::Duration;

use reqwest::header::{
    ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, ETAG, LAST_MODIFIED, RANGE,
};
use reqwest::{Client, Response, StatusCode};
use url::Url;

use crate::filename::derive_filename;
use crate::retry::{classify_status, EngineError, ErrorKind};
use crate::types::Probe;

const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Discovers size, range support and metadata with a HEAD request,
/// falling back to a one-byte ranged GET when HEAD is not usable.
pub async fn probe(client: &Client, url: &Url) -> Result<Probe, EngineError> {
    let head = client
        .head(url.clone())
        .timeout(PROBE_TIMEOUT)
        .send()
        .await
        .map_err(network_error)?;

    if head.status().is_success() {
        if let Some(total) = content_length(&head) {
            let supports_ranges = accepts_ranges(&head);
            return Ok(build_probe(&head, Some(total), supports_ranges));
        }
    }

    let response = client
        .get(url.clone())
        .header(RANGE, "bytes=0-0")
        .timeout(PROBE_TIMEOUT)
        .send()
        .await
        .map_err(network_error)?;

    let status = response.status();
    if !status.is_success() {
        return Err(EngineError::new(
            classify_status(status.as_u16()),
            format!("probe failed with HTTP {status}"),
        ));
    }

    let total = total_from_content_range(&response).or_else(|| content_length(&response));
    let supports_ranges = status == StatusCode::PARTIAL_CONTENT || accepts_ranges(&response);
    Ok(build_probe(&response, total, supports_ranges))
}

fn build_probe(response: &Response, total_bytes: Option<u64>, supports_ranges: bool) -> Probe {
    let final_url = response.url().clone();
    let headers = response.headers();
    let filename = headers
        .get(CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .map(|disposition| derive_filename(Some(disposition), &final_url));
    Probe {
        final_url,
        filename,
        total_bytes,
        supports_ranges,
        etag: header_string(headers, ETAG),
        last_modified: header_string(headers, LAST_MODIFIED),
    }
}

fn header_string(
    headers: &reqwest::header::HeaderMap,
    name: reqwest::header::HeaderName,
) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
}

fn content_length(response: &Response) -> Option<u64> {
    response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
}

pub(crate) fn total_from_content_range(response: &Response) -> Option<u64> {
    response
        .headers()
        .get(CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.rsplit_once('/'))
        .and_then(|(_, total)| total.parse().ok())
}

fn accepts_ranges(response: &Response) -> bool {
    response
        .headers()
        .get(ACCEPT_RANGES)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("bytes"))
}

fn network_error(error: reqwest::Error) -> EngineError {
    let kind = if error.is_timeout() {
        ErrorKind::Timeout
    } else {
        ErrorKind::Network
    };
    EngineError::new(kind, error.to_string())
}
