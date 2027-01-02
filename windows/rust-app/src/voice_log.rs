//! Timing log for voice requests: how long each step took, and whether it produced an action.
//! It never stores the words that were said, only the numbers.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const LOG_FILE: &str = "voice-log.jsonl";
/// The log starts again in a fresh file once it passes this size.
const MAX_BYTES: u64 = 512 * 1024;

/// One request's step timings, in milliseconds.
pub struct Timing {
    pub transcribe_ms: u128,
    pub understand_ms: u128,
    pub proposed: bool,
}

/// A short line for the Voice tab, e.g. "Last request: heard in 0.8 s, understood in 1.4 s".
pub fn summary(t: &Timing) -> String {
    format!(
        "Last request: heard in {:.1} s, understood in {:.1} s",
        t.transcribe_ms as f64 / 1000.0,
        t.understand_ms as f64 / 1000.0
    )
}

/// One JSON line per request, appended to the data folder.
pub fn line(t: &Timing, unix_seconds: u64) -> String {
    format!(
        "{{\"at\":{unix_seconds},\"transcribe_ms\":{},\"understand_ms\":{},\"proposed\":{}}}\n",
        t.transcribe_ms, t.understand_ms, t.proposed
    )
}

/// Appends a request's timings to the log. Failures are ignored: logging must never block a
/// command.
pub fn append(root: &Path, t: &Timing) {
    let path = root.join(LOG_FILE);
    if fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = fs::rename(&path, root.join("voice-log.old.jsonl"));
    }
    let at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(line(t, at).as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_hold_numbers_only() {
        let t = Timing {
            transcribe_ms: 812,
            understand_ms: 1400,
            proposed: true,
        };
        let text = line(&t, 100);
        assert_eq!(
            text,
            "{\"at\":100,\"transcribe_ms\":812,\"understand_ms\":1400,\"proposed\":true}\n"
        );
        assert_eq!(summary(&t), "Last request: heard in 0.8 s, understood in 1.4 s");
    }
}
