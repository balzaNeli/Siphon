//! Checks that a saved partial download still matches the remote resource.

use reqwest::header::{IF_RANGE, RANGE};

use crate::http::common::{check_partial, if_range_validator, network_error};
use crate::retry::{classify_status, EngineError, ErrorKind};
use crate::types::{Probe, ResumeState};

/// Asks for one byte of the first missing range, guarded by `If-Range`: a 206 proves the
/// stored bytes are still valid, a 200 means the resource changed.
pub(crate) async fn validate_resume(
    client: &reqwest::Client,
    probed: &Probe,
    resume: &ResumeState,
) -> Result<(), EngineError> {
    if !probed.supports_ranges {
        return Err(EngineError::new(
            ErrorKind::ResourceChanged,
            "server no longer supports range requests",
        ));
    }
    if let Some(total) = probed.total_bytes {
        if total != resume.total_bytes {
            return Err(EngineError::new(
                ErrorKind::ResourceChanged,
                "resource size changed",
            ));
        }
    }
    let Some(first_missing) = resume.missing_ranges().first().copied() else {
        return Ok(());
    };
    let start = first_missing.start;

    let mut request = client
        .get(probed.final_url.clone())
        .header(RANGE, format!("bytes={start}-{start}"));
    if let Some(validator) =
        if_range_validator(resume.etag.as_deref(), resume.last_modified.as_deref())
    {
        request = request.header(IF_RANGE, validator);
    }
    let response = request.send().await.map_err(network_error)?;
    match response.status() {
        reqwest::StatusCode::PARTIAL_CONTENT => {
            check_partial(&response, start, Some(resume.total_bytes))
        }
        reqwest::StatusCode::OK => Err(EngineError::new(
            ErrorKind::ResourceChanged,
            "resource changed since the download was paused",
        )),
        status => Err(EngineError::new(
            classify_status(status.as_u16()),
            format!("resume validation failed with HTTP {status}"),
        )),
    }
}
