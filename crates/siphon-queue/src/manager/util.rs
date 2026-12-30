//! Small helpers shared by the queue modules.

use std::time::{SystemTime, UNIX_EPOCH};

use siphon_core::hash::HashAlgorithm;

use super::QueueError;

/// Trims and validates an expected checksum: hex only, with the algorithm's length.
pub(super) fn normalize_expected_hash(
    hash: Option<String>,
    algo: Option<HashAlgorithm>,
) -> Result<(Option<String>, Option<HashAlgorithm>), QueueError> {
    let Some(hash) = hash
        .map(|hash| hash.trim().to_ascii_lowercase())
        .filter(|hash| !hash.is_empty())
    else {
        return Ok((None, algo));
    };
    let algo = algo.unwrap_or(HashAlgorithm::Sha256);
    let expected_len = match algo {
        HashAlgorithm::Sha256 => 64,
        HashAlgorithm::Md5 => 32,
    };
    if hash.len() != expected_len || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(QueueError::InvalidHash(format!(
            "informe {expected_len} caracteres hexadecimais para {}",
            algo_str(algo)
        )));
    }
    Ok((Some(hash), Some(algo)))
}

pub(super) fn algo_str(algorithm: HashAlgorithm) -> &'static str {
    match algorithm {
        HashAlgorithm::Sha256 => "sha256",
        HashAlgorithm::Md5 => "md5",
    }
}

pub(super) fn algo_from_str(value: &str) -> HashAlgorithm {
    match value {
        "md5" => HashAlgorithm::Md5,
        _ => HashAlgorithm::Sha256,
    }
}

pub(super) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

pub(super) fn report(context: &str, error: impl std::fmt::Display) {
    eprintln!("siphon-queue: {context}: {error}");
}

#[cfg(test)]
mod tests {
    use siphon_core::hash::HashAlgorithm;

    use super::*;

    #[test]
    fn normalizes_and_validates_expected_hashes() {
        let sha = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD ";
        let (hash, algo) = normalize_expected_hash(Some(sha.into()), None).unwrap();
        assert_eq!(
            hash.as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert_eq!(algo, Some(HashAlgorithm::Sha256));
        assert!(normalize_expected_hash(Some("deadbeef".into()), None).is_err());
        assert!(normalize_expected_hash(Some("zz".repeat(16)), Some(HashAlgorithm::Md5)).is_err());
        assert_eq!(
            normalize_expected_hash(Some("  ".into()), None).unwrap().0,
            None
        );
    }
}
