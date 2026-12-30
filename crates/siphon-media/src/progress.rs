//! Progress lines printed through our `--progress-template`, summed across the streams
//! of one capture (yt-dlp downloads video and audio one after the other).

/// Prefix of the lines our progress template prints.
pub const MARKER: &str = "[siphon]";

/// `download:` makes yt-dlp use it for every download progress update.
pub fn template() -> String {
    format!(
        "download:{MARKER} %(progress.status)s %(progress.downloaded_bytes)s \
         %(progress.total_bytes)s %(progress.total_bytes_estimate)s"
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressLine {
    pub finished: bool,
    pub downloaded: u64,
    pub total: Option<u64>,
}

impl ProgressLine {
    pub fn parse(line: &str) -> Option<Self> {
        let mut fields = line.trim().strip_prefix(MARKER)?.split_whitespace();
        let status = fields.next()?;
        let downloaded = number(fields.next()?)?;
        let total = fields.next().and_then(number);
        let estimate = fields.next().and_then(number);
        Some(Self {
            finished: status == "finished",
            downloaded,
            total: total.or(estimate),
        })
    }
}

/// yt-dlp prints `NA` for unknown values and sometimes floats for estimates.
fn number(field: &str) -> Option<u64> {
    field
        .parse::<u64>()
        .ok()
        .or_else(|| field.parse::<f64>().ok().map(|value| value.max(0.0) as u64))
}

#[derive(Debug, Default)]
pub struct ProgressTracker {
    finished_streams: u64,
    current: u64,
    current_total: Option<u64>,
}

impl ProgressTracker {
    pub fn record(&mut self, line: &ProgressLine) {
        if line.downloaded < self.current {
            // A new stream started without a `finished` line for the previous one.
            self.finished_streams = self
                .finished_streams
                .saturating_add(self.current_total.unwrap_or(self.current).max(self.current));
        }
        if line.finished {
            self.finished_streams = self
                .finished_streams
                .saturating_add(line.total.unwrap_or(line.downloaded).max(line.downloaded));
            self.current = 0;
            self.current_total = None;
        } else {
            self.current = line.downloaded;
            self.current_total = line.total;
        }
    }

    pub fn downloaded(&self) -> u64 {
        self.finished_streams.saturating_add(self.current)
    }

    /// Lower bound of the capture's size: streams still to come are unknown.
    pub fn known_total(&self) -> Option<u64> {
        match self.current_total {
            Some(total) => self.finished_streams.checked_add(total),
            None if self.finished_streams > 0 => Some(self.finished_streams),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> ProgressLine {
        ProgressLine::parse(text).unwrap()
    }

    #[test]
    fn oversized_stream_totals_never_wrap() {
        let mut tracker = ProgressTracker::default();
        tracker.record(&line("[siphon] finished 18446744073709551615 NA NA"));
        tracker.record(&line("[siphon] downloading 1 2 NA"));
        assert_eq!(tracker.known_total(), None);
        assert_eq!(tracker.downloaded(), u64::MAX);
        tracker.record(&line("[siphon] finished 2 2 NA"));
        assert_eq!(tracker.downloaded(), u64::MAX);
    }

    #[test]
    fn parses_our_lines_and_ignores_the_rest() {
        assert_eq!(
            line("[siphon] downloading 512 1024 NA"),
            ProgressLine {
                finished: false,
                downloaded: 512,
                total: Some(1024)
            }
        );
        assert_eq!(line("[siphon] downloading 10 NA 2048.5").total, Some(2048));
        assert_eq!(line("[siphon] downloading 10 NA NA").total, None);
        assert!(ProgressLine::parse("[download] Destination: x.mp4").is_none());
        assert!(ProgressLine::parse("[siphon] downloading NA NA NA").is_none());
    }

    #[test]
    fn sums_video_then_audio() {
        let mut tracker = ProgressTracker::default();
        tracker.record(&line("[siphon] downloading 300 600 NA"));
        assert_eq!(tracker.downloaded(), 300);
        assert_eq!(tracker.known_total(), Some(600));
        tracker.record(&line("[siphon] finished 600 600 NA"));
        tracker.record(&line("[siphon] downloading 100 400 NA"));
        assert_eq!(tracker.downloaded(), 700);
        assert_eq!(tracker.known_total(), Some(1000));
        tracker.record(&line("[siphon] finished 400 400 NA"));
        assert_eq!(tracker.downloaded(), 1000);
    }

    #[test]
    fn a_restarting_counter_means_a_new_stream() {
        let mut tracker = ProgressTracker::default();
        tracker.record(&line("[siphon] downloading 500 600 NA"));
        tracker.record(&line("[siphon] downloading 50 400 NA"));
        assert_eq!(tracker.downloaded(), 650);
    }
}
