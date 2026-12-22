use std::path::Path;

use url::Url;

const MAX_FILENAME_CHARS: usize = 200;
const WINDOWS_RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Picks the best available name: `Content-Disposition` (RFC 5987 aware), then the URL path.
pub fn derive_filename(content_disposition: Option<&str>, url: &Url) -> String {
    let from_header = content_disposition.and_then(parse_content_disposition);
    let from_url = url
        .path_segments()
        .and_then(|mut segments| segments.next_back())
        .filter(|segment| !segment.is_empty())
        .map(percent_decode);
    let raw = from_header
        .or(from_url)
        .unwrap_or_else(|| "download".to_string());
    sanitize_filename(&raw)
}

fn parse_content_disposition(value: &str) -> Option<String> {
    let mut plain: Option<String> = None;
    for (name, raw) in disposition_params(value) {
        if name.eq_ignore_ascii_case("filename*") {
            // charset'language'percent-encoded-value
            let encoded = raw.splitn(3, '\'').nth(2).unwrap_or(&raw);
            let decoded = percent_decode(encoded);
            if !decoded.is_empty() {
                return Some(decoded);
            }
        } else if name.eq_ignore_ascii_case("filename") && !raw.is_empty() {
            plain = Some(raw);
        }
    }
    plain
}

/// Splits `type; a=1; b="x;y"` into parameters, honouring quoted strings and `\` escapes.
fn disposition_params(value: &str) -> Vec<(String, String)> {
    let mut params = Vec::new();
    let mut chars = value.chars().peekable();
    // Skip the disposition type.
    for c in chars.by_ref() {
        if c == ';' {
            break;
        }
    }
    loop {
        while chars.peek().is_some_and(|c| c.is_whitespace() || *c == ';') {
            chars.next();
        }
        if chars.peek().is_none() {
            break;
        }
        let mut name = String::new();
        while let Some(&c) = chars.peek() {
            if c == '=' || c == ';' {
                break;
            }
            name.push(c);
            chars.next();
        }
        if chars.peek() != Some(&'=') {
            continue;
        }
        chars.next();
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        let mut val = String::new();
        if chars.peek() == Some(&'"') {
            chars.next();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => {
                        if let Some(escaped) = chars.next() {
                            val.push(escaped);
                        }
                    }
                    '"' => break,
                    other => val.push(other),
                }
            }
            for c in chars.by_ref() {
                if c == ';' {
                    break;
                }
            }
        } else {
            for c in chars.by_ref() {
                if c == ';' {
                    break;
                }
                val.push(c);
            }
            val = val.trim().to_string();
        }
        params.push((name.trim().to_string(), val));
    }
    params
}

/// Keeps only the final path component and makes it safe on Windows and Linux.
pub fn sanitize_filename(raw: &str) -> String {
    let last = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    let cleaned: String = last
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .collect();
    let trimmed = cleaned.trim().trim_end_matches([' ', '.']);
    if trimmed.is_empty() {
        return "download".to_string();
    }

    let stem = trimmed.split('.').next().unwrap_or(trimmed).trim_end();
    let reserved = WINDOWS_RESERVED.contains(&stem.to_ascii_uppercase().as_str());
    let safe = if reserved {
        format!("_{trimmed}")
    } else {
        trimmed.to_string()
    };
    truncate_preserving_extension(&safe, MAX_FILENAME_CHARS)
}

fn truncate_preserving_extension(name: &str, max: usize) -> String {
    if name.chars().count() <= max {
        return name.to_string();
    }
    let path = Path::new(name);
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| format!(".{ext}"))
        .unwrap_or_default();
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    let budget = max.saturating_sub(extension.chars().count());
    let truncated: String = stem.chars().take(budget).collect();
    format!("{truncated}{extension}")
}

/// Adds a ` (n)` suffix before the extension until the name is free in `dir`.
pub fn unique_filename(dir: &Path, filename: &str) -> String {
    unique_filename_with(filename, |candidate| !dir.join(candidate).exists())
}

/// Like [`unique_filename`], with the caller deciding which names are free
/// (for instance, also excluding names reserved by queued downloads).
pub fn unique_filename_with(filename: &str, mut is_free: impl FnMut(&str) -> bool) -> String {
    if is_free(filename) {
        return filename.to_string();
    }
    let path = Path::new(filename);
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| format!(".{ext}"))
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filename);
    for n in 1u32..100_000 {
        let candidate = format!("{stem} ({n}){extension}");
        if is_free(&candidate) {
            return candidate;
        }
    }
    format!("{stem} ({:016x}){extension}", fastrand::u64(..))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_value(bytes[i + 1]), hex_value(bytes[i + 2])) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::*;

    #[test]
    fn prefers_rfc5987_content_disposition() {
        let url = Url::parse("https://example.com/a8f92b_final_v2.zip").unwrap();
        let cd = "attachment; filename*=UTF-8''Relat%C3%B3rio%20final.pdf";
        assert_eq!(derive_filename(Some(cd), &url), "Relatório final.pdf");
    }

    #[test]
    fn parses_quoted_names_with_semicolons_and_any_case() {
        let url = Url::parse("https://example.com/x").unwrap();
        assert_eq!(
            derive_filename(Some(r#"attachment; FILENAME="a;b \"c\".txt""#), &url),
            "a;b c.txt"
        );
        assert_eq!(
            derive_filename(Some("attachment; Filename*=UTF-8''r%C3%A9.pdf"), &url),
            "ré.pdf"
        );
        assert_eq!(
            derive_filename(Some("attachment; filename=plain.zip; size=10"), &url),
            "plain.zip"
        );
    }

    #[test]
    fn unique_name_respects_custom_reservations() {
        let taken = ["a.zip", "a (1).zip"];
        assert_eq!(
            unique_filename_with("a.zip", |name| !taken.contains(&name)),
            "a (2).zip"
        );
    }

    #[test]
    fn strips_traversal_and_windows_reserved_names() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("CON.txt"), "_CON.txt");
        assert_eq!(sanitize_filename("nome. "), "nome");
    }

    #[test]
    fn disambiguates_existing_names() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("arquivo.zip"), b"x").unwrap();
        assert_eq!(
            unique_filename(dir.path(), "arquivo.zip"),
            "arquivo (1).zip"
        );
    }
}
