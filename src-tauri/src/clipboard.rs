use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use url::Url;

use crate::state::AppState;

const POLL_INTERVAL: Duration = Duration::from_millis(500);

/// Extracts the first http(s) or magnet link from free text, stripping trailing
/// punctuation.
pub fn extract_first_download_url(text: &str) -> Option<Url> {
    text.split_whitespace().find_map(|token| {
        let trimmed = token.trim_matches(|c: char| {
            matches!(
                c,
                '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '"' | '\'' | '>'
            )
        });
        let lower = trimmed.get(..8).unwrap_or(trimmed).to_ascii_lowercase();
        if !(lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("magnet:?"))
        {
            return None;
        }
        let url = Url::parse(trimmed).ok()?;
        matches!(url.scheme(), "http" | "https" | "magnet").then_some(url)
    })
}

#[derive(Default)]
pub struct ClipboardWatcher {
    last_seen: Option<String>,
}

impl ClipboardWatcher {
    pub fn poll(&mut self, text: &str) -> Option<Url> {
        if self.last_seen.as_deref() == Some(text) {
            return None;
        }
        self.last_seen = Some(text.to_string());
        extract_first_download_url(text)
    }

    /// Notes the current text without reporting it, so turning monitoring back on does
    /// not announce something copied while it was off.
    pub fn observe(&mut self, text: &str) {
        self.last_seen = Some(text.to_string());
    }
}

pub fn spawn_clipboard_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        let Ok(mut clipboard) = arboard::Clipboard::new() else {
            return;
        };
        let mut watcher = ClipboardWatcher::default();
        loop {
            std::thread::sleep(POLL_INTERVAL);
            let Some(monitoring) = app
                .try_state::<AppState>()
                .map(|state| state.clipboard_monitoring.load(Ordering::Relaxed))
            else {
                continue;
            };
            let Ok(text) = clipboard.get_text() else {
                continue;
            };
            if !monitoring {
                watcher.observe(&text);
                continue;
            }
            if let Some(url) = watcher.poll(&text) {
                crate::events::report_failure(
                    "emitir URL copiada",
                    app.emit("clipboard:url", url.to_string()),
                );
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_first_url_stripping_trailing_punctuation() {
        assert_eq!(
            extract_first_download_url("Veja https://example.com/file.zip.")
                .unwrap()
                .as_str(),
            "https://example.com/file.zip"
        );
        assert_eq!(
            extract_first_download_url("https://a.com/x https://b.com/y")
                .unwrap()
                .as_str(),
            "https://a.com/x"
        );
        assert!(extract_first_download_url("sem link aqui").is_none());
    }

    #[test]
    fn recognizes_magnet_links() {
        let magnet = "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=pack";
        assert_eq!(
            extract_first_download_url(&format!("baixe: {magnet}."))
                .unwrap()
                .as_str(),
            magnet
        );
        assert!(extract_first_download_url("magnet: sem link").is_none());
    }

    #[test]
    fn ignores_text_copied_while_monitoring_was_off() {
        let mut watcher = ClipboardWatcher::default();
        watcher.observe("https://example.com/a.zip");
        assert!(watcher.poll("https://example.com/a.zip").is_none());
    }

    #[test]
    fn deduplicates_same_url() {
        let mut watcher = ClipboardWatcher::default();
        assert!(watcher.poll("https://example.com/a.zip").is_some());
        assert!(watcher.poll("https://example.com/a.zip").is_none());
        assert!(watcher.poll("https://example.com/b.zip").is_some());
    }
}
