use serde::Deserialize;
use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::process::Command;

#[derive(Deserialize)]
struct Ocr {
    text: String,
}

pub fn read_primary_screen() -> Result<String, String> {
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("screen.ps1"),
        ])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Windows OCR failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let result: Ocr = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    Ok(result.text.chars().take(12000).collect())
}

/// One OCR word with its bounding box in screen pixels.
#[derive(Clone, Debug, Deserialize)]
pub struct ScreenWord {
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A large region of solid color (for requests like "click the red button").
#[derive(Clone, Debug, Deserialize)]
pub struct ScreenBlob {
    pub label: String,
    pub x: i32,
    pub y: i32,
    #[allow(dead_code)]
    pub w: i32,
    #[allow(dead_code)]
    pub h: i32,
}

#[derive(Clone, Debug, Default)]
pub struct ScreenScan {
    pub words: Vec<ScreenWord>,
    pub blob: Option<ScreenBlob>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScreenTarget {
    pub x: i32,
    pub y: i32,
    pub label: String,
    /// True when this came from a solid color region rather than OCR text.
    pub color: bool,
}

const COLORS: [&str; 7] = ["red", "green", "blue", "yellow", "orange", "purple", "pink"];

/// Captures the primary screen and returns OCR word boxes, plus a named color blob
/// when requested. Unlike `read_primary_screen`, this has no countdown delay.
pub fn scan_screen(color: Option<&str>) -> Result<ScreenScan, String> {
    let mut script = tempfile::Builder::new()
        .suffix(".ps1")
        .tempfile()
        .map_err(|e| e.to_string())?;
    std::io::Write::write_all(&mut script, include_str!("screen-find.ps1").as_bytes())
        .map_err(|e| e.to_string())?;
    let mut command = Command::new("powershell.exe");
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(script.path());
    if let Some(color) = color.filter(|c| !c.is_empty()) {
        command.args(["-Color", color]);
    }
    let output = command
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Windows OCR failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    let line = raw
        .lines()
        .rev()
        .find(|l| l.trim().starts_with('{'))
        .ok_or_else(|| "Screen scan returned no result.".to_string())?;
    let value: Value = serde_json::from_str(line.trim()).map_err(|e| e.to_string())?;
    let words = match value.get("words") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|v| serde_json::from_value(v.clone()).ok())
            .collect(),
        Some(Value::Object(_)) => value
            .get("words")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .into_iter()
            .collect(),
        _ => Vec::new(),
    };
    let blob = match value.get("blob") {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone()).ok(),
        _ => None,
    };
    Ok(ScreenScan { words, blob })
}

fn normalized_token(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn tokenize(query: &str) -> Vec<String> {
    let tokens: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .map(normalized_token)
        .filter(|t| !t.is_empty())
        .filter(|t| !matches!(t.as_str(), "the" | "a" | "an" | "on" | "of" | "in" | "at"))
        .collect();
    // Generic UI words ("C option", "the red button") are ignored when the
    // request also names an actual label.
    let specific: Vec<String> = tokens
        .iter()
        .filter(|t| {
            !matches!(
                t.as_str(),
                "button" | "buttons" | "option" | "options" | "choice" | "choices"
            )
        })
        .cloned()
        .collect();
    if specific.is_empty() {
        tokens
    } else {
        specific
    }
}

fn levenshtein(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let old = row[j + 1];
            row[j + 1] = (row[j] + 1)
                .min(old + 1)
                .min(diagonal + usize::from(x != y));
            diagonal = old;
        }
    }
    row[b.len()]
}

/// Scores how well one OCR word matches a query token. `None` means no match.
fn token_score(query: &str, word: &str) -> Option<u32> {
    let q = normalized_token(query);
    let w = normalized_token(word);
    if q.is_empty() || w.is_empty() {
        return None;
    }
    if q == w {
        return Some(100);
    }
    if (q.chars().count() >= 4 && w.starts_with(&q)) || (w.chars().count() >= 4 && q.starts_with(&w))
    {
        return Some(80);
    }
    let qc: Vec<char> = q.chars().collect();
    let wc: Vec<char> = w.chars().collect();
    if qc.len() >= 4 && wc.len() >= 4 {
        let allowed = if qc.len().min(wc.len()) >= 6 { 2 } else { 1 };
        if levenshtein(&qc, &wc) <= allowed {
            return Some(60);
        }
    }
    None
}

fn union_center(words: &[ScreenWord]) -> (i32, i32) {
    let min_x = words.iter().map(|w| w.x).min().unwrap_or(0);
    let min_y = words.iter().map(|w| w.y).min().unwrap_or(0);
    let max_x = words
        .iter()
        .map(|w| w.x + w.w.max(1))
        .max()
        .unwrap_or(min_x + 1);
    let max_y = words
        .iter()
        .map(|w| w.y + w.h.max(1))
        .max()
        .unwrap_or(min_y + 1);
    ((min_x + max_x) / 2, (min_y + max_y) / 2)
}

/// Finds the best OCR word or phrase matching a spoken description such as
/// "YouTube Brazilian" or "Send". Longer phrases are preferred; if only part of
/// a multi-word request is visible, the best matching word is used as a fallback.
pub fn best_text_target(words: &[ScreenWord], query: &str) -> Option<ScreenTarget> {
    let tokens = tokenize(query);
    if tokens.is_empty() || words.is_empty() {
        return None;
    }
    for window_len in (1..=tokens.len()).rev() {
        if window_len > words.len() {
            continue;
        }
        let mut best: Option<(u32, ScreenTarget)> = None;
        for start in 0..=words.len() - window_len {
            let window = &words[start..start + window_len];
            let mut score = 0u32;
            let mut all = true;
            for qt in &tokens {
                match window
                    .iter()
                    .filter_map(|w| token_score(qt, &w.text))
                    .max()
                {
                    Some(s) => score += s,
                    None => {
                        all = false;
                        break;
                    }
                }
            }
            if !all {
                continue;
            }
            let label = window
                .iter()
                .map(|w| w.text.trim())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let (x, y) = union_center(window);
            let target = ScreenTarget {
                x,
                y,
                label,
                color: false,
            };
            if best.as_ref().is_none_or(|(b, _)| score > *b) {
                best = Some((score, target));
            }
        }
        if let Some((_, target)) = best {
            return Some(target);
        }
    }
    // Fallback: part of the description is visible (e.g. "Brazil" for "YouTube Brazilian").
    let mut best: Option<(u32, ScreenTarget)> = None;
    for qt in &tokens {
        if qt.chars().count() < 4 {
            continue;
        }
        for word in words {
            if let Some(score) = token_score(qt, &word.text) {
                if score < 80 {
                    continue;
                }
                let better = best.as_ref().is_none_or(|(b, _)| score > *b);
                if better {
                    let (x, y) = (
                        word.x + word.w.max(1) / 2,
                        word.y + word.h.max(1) / 2,
                    );
                    best = Some((
                        score,
                        ScreenTarget {
                            x,
                            y,
                            label: word.text.trim().to_owned(),
                            color: false,
                        },
                    ));
                }
            }
        }
    }
    best.map(|(_, target)| target)
}

/// Returns the first color name mentioned in the request, if any.
pub fn color_word(query: &str) -> Option<&'static str> {
    tokenize(query).into_iter().find_map(|t| {
        COLORS
            .iter()
            .copied()
            .find(|c| *c == t.as_str())
    })
}

/// Removes color words from a query, returning the remaining text if any.
pub fn without_color_words(query: &str) -> String {
    query
        .split_whitespace()
        .filter(|part| {
            let token = normalized_token(part);
            !COLORS.contains(&token.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn blob_target(blob: ScreenBlob) -> ScreenTarget {
    ScreenTarget {
        x: blob.x,
        y: blob.y,
        label: blob.label,
        color: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, x: i32, y: i32) -> ScreenWord {
        ScreenWord {
            text: text.into(),
            x,
            y,
            w: 60,
            h: 20,
        }
    }

    #[test]
    fn matches_visible_labels_and_fuzzy_phrases() {
        let words = vec![
            word("YouTube", 10, 10),
            word("Brazilian", 80, 10),
            word("Settings", 300, 100),
            word("Cancel", 400, 200),
        ];
        let t = best_text_target(&words, "YouTube Brazilian").unwrap();
        assert_eq!(t.label, "YouTube Brazilian");
        assert_eq!((t.x, t.y), (75, 20));
        let t = best_text_target(&words, "youtub brazil").unwrap();
        assert_eq!(t.label, "YouTube Brazilian");
        let t = best_text_target(&words, "cancel button").unwrap();
        assert_eq!(t.label, "Cancel");
        assert!(best_text_target(&words, "red").is_none());
        assert!(best_text_target(&words, "nonexistent").is_none());
        // A single-letter option label ("C") matches only itself, never "Cancel".
        let options = vec![
            word("Cancel", 400, 200),
            word("A", 50, 300),
            word("B", 50, 340),
            word("C", 50, 380),
        ];
        let t = best_text_target(&options, "C").unwrap();
        assert_eq!(t.label, "C");
        assert_eq!((t.x, t.y), (80, 390));
        let t = best_text_target(&options, "C option").unwrap();
        assert_eq!(t.label, "C");
        let t = best_text_target(&options, "the C choice").unwrap();
        assert_eq!(t.label, "C");
        // Partial fallback: only "Brazil" visible for "YouTube Brazilian".
        let partial = vec![word("Brazil", 50, 60), word("Home", 10, 10)];
        let t = best_text_target(&partial, "YouTube Brazilian").unwrap();
        assert_eq!(t.label, "Brazil");
        assert_eq!((t.x, t.y), (80, 70));
    }

    #[test]
    fn detects_color_words_in_queries() {
        assert_eq!(color_word("click on the red button"), Some("red"));
        assert_eq!(color_word("YouTube Brazilian"), None);
        assert_eq!(without_color_words("red submit"), "submit");
        assert_eq!(without_color_words("red"), "");
    }

    #[test]
    fn maps_blob_to_click_point() {
        let t = blob_target(ScreenBlob {
            label: "red".into(),
            x: 120,
            y: 80,
            w: 100,
            h: 40,
        });
        assert_eq!((t.x, t.y), (120, 80));
        assert!(t.color);
    }
}