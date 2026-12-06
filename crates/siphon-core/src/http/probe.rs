use std::time::Duration;

use reqwest::header::{
    ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, ETAG,
    LAST_MODIFIED, RANGE,
};
use reqwest::{Client, Response, StatusCode};
use url::Url;

use crate::filename::derive_filename;
use crate::protocol::Protocol;
use crate::retry::{classify_status, EngineError};
use crate::types::Probe;

const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Discovers size, range support and metadata with a HEAD request, falling back to a
/// one-byte ranged GET when HEAD fails, has no size or does not announce range support
/// (many servers omit `Accept-Ranges` on HEAD yet serve ranges fine).
pub async fn probe(client: &Client, url: &Url) -> Result<Probe, EngineError> {
    let head = client.head(url.clone()).timeout(PROBE_TIMEOUT).send().await;
    if let Ok(head) = &head {
        if head.status().is_success() && accepts_ranges(head) {
            if let Some(total) = content_length(head) {
                return Ok(build_probe(head, Some(total), true));
            }
        }
    }

    let response = match client
        .get(url.clone())
        .header(RANGE, "bytes=0-0")
        .timeout(PROBE_TIMEOUT)
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => {
            return match head_fallback(&head) {
                Some(probe) => Ok(probe),
                None => Err(network_error(error)),
            }
        }
    };

    let status = response.status();
    if !status.is_success() {
        if let Some(probe) = head_fallback(&head) {
            return Ok(probe);
        }
        return Err(EngineError::new(
            classify_status(status.as_u16()),
            format!("probe failed with HTTP {status}"),
        ));
    }

    let total = if status == StatusCode::PARTIAL_CONTENT {
        total_from_content_range(&response)
    } else {
        content_length(&response)
    };
    let supports_ranges = status == StatusCode::PARTIAL_CONTENT || accepts_ranges(&response);
    Ok(build_probe(&response, total, supports_ranges))
}

/// A HEAD that worked is still better than nothing when the ranged GET fails.
fn head_fallback(head: &Result<Response, reqwest::Error>) -> Option<Probe> {
    let head = head.as_ref().ok()?;
    if !head.status().is_success() {
        return None;
    }
    let total = content_length(head)?;
    Some(build_probe(head, Some(total), false))
}

fn build_probe(response: &Response, total_bytes: Option<u64>, supports_ranges: bool) -> Probe {
    let final_url = response.url().clone();
    let headers = response.headers();
    let disposition = headers
        .get(CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok());
    // Without Content-Disposition the name still comes from the URL path.
    let filename = Some(derive_filename(disposition, &final_url));
    Probe {
        final_url,
        filename,
        total_bytes,
        supports_ranges,
        etag: header_string(headers, ETAG),
        last_modified: header_string(headers, LAST_MODIFIED),
        content_type: header_string(headers, CONTENT_TYPE),
        protocol: Protocol::Http,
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
    crate::http::common::network_error(error)
}
