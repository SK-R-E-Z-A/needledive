use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::Path,
};

const MAX_CORRECTIONS: usize = 400;
const MAX_VOCABULARY: usize = 800;
const MAX_PHRASE_WORDS: usize = 4;
/// Manually taught corrections may be longer than auto-learned ones, so
/// matching considers up to this many words.
const MAX_MATCH_WORDS: usize = 6;
const MAX_PHRASE_CHARS: usize = 60;
const MAX_DIFF_WORDS: usize = 80;

/// A learned "microphone heard X, user meant Y" replacement.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct Correction {
    /// Normalized lowercase phrase to match in transcripts.
    pub heard: String,
    /// Replacement text (original casing preserved).
    pub intended: String,
    #[serde(default)]
    pub count: u64,
    #[serde(default)]
    pub updated: u64,
}

/// A word or short phrase the user says often, ranked by successful usage.
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Term {
    pub term: String,
    #[serde(default)]
    pub count: u64,
    #[serde(default)]
    pub updated: u64,
}

/// Learning state persisted beside settings and memory (`learning.json`).
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Learning {
    pub enabled: bool,
    pub corrections: Vec<Correction>,
    pub vocabulary: BTreeMap<String, Term>,
}

impl Default for Learning {
    fn default() -> Self {
        Self {
            enabled: true,
            corrections: Vec::new(),
            vocabulary: BTreeMap::new(),
        }
    }
}

const FUNCTION_WORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "to", "of", "in", "on", "at", "for", "with", "from",
    "by", "is", "are", "was", "were", "be", "been", "being", "am", "it", "its", "this", "that",
    "these", "those", "my", "your", "our", "their", "his", "her", "me", "you", "we", "us",
    "them", "i", "he", "she", "they", "do", "does", "did", "not", "no", "yes", "yeah", "ok",
    "okay", "so", "if", "then", "than", "as", "up", "down", "out", "off", "over", "into", "onto",
    "about", "please", "can", "could", "would", "should", "will", "just", "like", "really",
    "very", "some", "any", "all", "more", "most", "here", "there", "when", "what", "which",
    "who", "how", "why", "where", "also", "too", "now", "again", "um", "uh", "uhh", "umm", "ah",
    "ahh", "er", "erm", "hmm", "hm", "eh", "well", "actually", "basically", "kinda", "sorta",
    "gonna", "wanna", "im", "youre", "dont", "cant", "wont", "lets", "got", "get", "want",
    "wants", "need", "needs", "one", "two", "three", "first", "next", "last", "new", "old",
    "thing", "things", "stuff", "way", "time", "today", "maybe", "probably", "quite", "pretty",
    "little", "bit", "id", "ill", "ive", "were", "weve", "go", "going",
];

const COMMAND_VERBS: &[&str] = &[
    "open", "opens", "opened", "opening", "launch", "launches", "start", "starts", "run", "runs",
    "fire", "fires", "close", "closes", "closed", "closing", "quit", "quits", "exit", "exits",
    "shut", "shuts", "show", "shows", "reveal", "reveals", "browse", "browses", "view", "views",
    "visit", "visits", "maximize", "maximizes", "minimize", "minimizes", "restore", "restores",
    "resize", "resizes", "scroll", "scrolls", "click", "clicks", "press", "presses", "tap",
    "taps", "type", "types", "typing", "write", "writes", "search", "searches", "find", "finds",
    "locate", "locates", "read", "reads", "describe", "describes", "scan", "scans", "remember",
    "remembers", "note", "notes", "keep", "keeps", "bring", "brings", "navigate", "navigates",
    "turn", "turns", "switch", "switches", "stop", "stops", "cancel", "cancels", "wait", "go",
    "goes", "say", "says", "tell", "tells", "make", "makes", "set", "sets", "change", "changes",
    "move", "moves",
];

const COMMAND_NOUNS: &[&str] = &[
    "project", "projects", "workspace", "workspaces", "folder", "folders", "directory",
    "directories", "file", "files", "website", "websites", "site", "sites", "settings",
    "setting", "screen", "screens", "window", "windows", "app", "apps", "application",
    "applications", "browser", "browsers", "button", "buttons", "element", "elements", "field",
    "fields", "box", "boxes", "text", "listening", "sleep", "page", "pages", "tab", "tabs",
    "bar", "bars", "menu", "menus", "name", "names",
];

fn is_function_word(word: &str) -> bool {
    FUNCTION_WORDS.contains(&word)
}

fn is_command_verb(word: &str) -> bool {
    COMMAND_VERBS.contains(&word)
}

fn is_command_word(word: &str) -> bool {
    is_command_verb(word) || COMMAND_NOUNS.contains(&word)
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || c == '’'
}

fn norm_token(raw: &str) -> String {
    let lowered: String = raw.chars().flat_map(char::to_lowercase).collect();
    let stripped = lowered
        .strip_suffix("'s")
        .or_else(|| lowered.strip_suffix("’s"))
        .unwrap_or(&lowered);
    stripped.chars().filter(|c| c.is_alphanumeric()).collect()
}

fn display_token(raw: &str) -> String {
    let trimmed = raw.trim_matches(|c: char| !c.is_alphanumeric());
    let lower = trimmed.to_lowercase();
    for suffix in ["'s", "’s"] {
        if lower.ends_with(suffix) {
            let cut = trimmed.len().saturating_sub(suffix.len());
            if trimmed.is_char_boundary(cut) && trimmed[cut..].eq_ignore_ascii_case(suffix) {
                return trimmed[..cut].to_owned();
            }
        }
    }
    trimmed.to_owned()
}

struct Token<'a> {
    raw: &'a str,
    key: String,
    start: usize,
    end: usize,
}

fn push_token<'a>(out: &mut Vec<Token<'a>>, text: &'a str, start: usize, end: usize) {
    let raw = &text[start..end];
    let key = norm_token(raw);
    if !key.is_empty() {
        out.push(Token {
            raw,
            key,
            start,
            end,
        });
    }
}

fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices() {
        if is_word_char(c) {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            push_token(&mut out, text, s, i);
        }
    }
    if let Some(s) = start {
        push_token(&mut out, text, s, text.len());
    }
    out
}

fn normalize_phrase(text: &str) -> String {
    tokens(text)
        .iter()
        .map(|t| t.key.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn verb_group(word: &str) -> Option<&'static str> {
    match word {
        "open" | "launch" | "start" | "run" | "fire" => Some("open"),
        "close" | "quit" | "exit" | "shut" => Some("close"),
        _ => None,
    }
}

fn same_token(a: &str, b: &str) -> bool {
    a == b || matches!((verb_group(a), verb_group(b)), (Some(x), Some(y)) if x == y)
}

fn strip_leading<'t, 'a>(tokens: &'t [Token<'a>]) -> &'t [Token<'a>] {
    let mut i = 0;
    while i < tokens.len() {
        let key = tokens[i].key.as_str();
        if is_function_word(key) || is_command_verb(key) {
            i += 1;
        } else {
            break;
        }
    }
    &tokens[i..]
}

fn flush_hunk(
    removed: &mut Vec<usize>,
    added: &mut Vec<usize>,
    hunks: &mut Vec<(Vec<usize>, Vec<usize>)>,
) {
    if !removed.is_empty() && !added.is_empty() {
        hunks.push((std::mem::take(removed), std::mem::take(added)));
    } else {
        removed.clear();
        added.clear();
    }
}

/// Aligns two token sequences by LCS and returns the changed spans as
/// `(removed heard indices, added intended indices)` pairs.
fn diff_hunks(heard: &[Token], intended: &[Token]) -> Vec<(Vec<usize>, Vec<usize>)> {
    let m = heard.len();
    let n = intended.len();
    let mut dp = vec![vec![0u16; n + 1]; m + 1];
    for a in (0..m).rev() {
        for b in (0..n).rev() {
            dp[a][b] = if same_token(&heard[a].key, &intended[b].key) {
                dp[a + 1][b + 1] + 1
            } else {
                dp[a + 1][b].max(dp[a][b + 1])
            };
        }
    }
    let mut hunks = Vec::new();
    let mut removed = Vec::new();
    let mut added = Vec::new();
    let (mut a, mut b) = (0, 0);
    while a < m && b < n {
        if same_token(&heard[a].key, &intended[b].key) {
            flush_hunk(&mut removed, &mut added, &mut hunks);
            a += 1;
            b += 1;
        } else if dp[a + 1][b] >= dp[a][b + 1] {
            removed.push(a);
            a += 1;
        } else {
            added.push(b);
            b += 1;
        }
    }
    while a < m {
        removed.push(a);
        a += 1;
    }
    while b < n {
        added.push(b);
        b += 1;
    }
    flush_hunk(&mut removed, &mut added, &mut hunks);
    hunks
}

/// Validates a candidate replacement pair learned from two transcripts.
fn clean_pair(removed: &str, added: &str) -> Option<(String, String)> {
    let key = normalize_phrase(removed);
    let value = added
        .trim()
        .trim_matches(|c: char| {
            c.is_whitespace() || matches!(c, ',' | '.' | ';' | ':' | '!' | '?')
        })
        .to_owned();
    let value_key = normalize_phrase(&value);
    if key.is_empty() || value_key.is_empty() || key == value_key {
        return None;
    }
    let removed_words: Vec<&str> = key.split(' ').collect();
    let value_words: Vec<&str> = value_key.split(' ').collect();
    if removed_words.len() > MAX_PHRASE_WORDS || value_words.len() > MAX_PHRASE_WORDS {
        return None;
    }
    if key.chars().filter(|c| c.is_alphanumeric()).count() < 3
        || key.chars().count() > MAX_PHRASE_CHARS
        || value.chars().count() > MAX_PHRASE_CHARS
    {
        return None;
    }
    if key.contains(['\\', '/', ':', '?', '!'])
        || value
            .chars()
            .any(|c| matches!(c, '\\' | '/' | ':' | '\n' | '\r'))
    {
        return None;
    }
    if removed_words.iter().all(|w| is_function_word(w))
        || value_words.iter().all(|w| is_function_word(w))
    {
        return None;
    }
    Some((key, value))
}

impl Learning {
    pub fn load(path: &Path) -> Self {
        fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(path, bytes).map_err(|e| e.to_string())
    }
    pub fn clear(&mut self) {
        self.corrections.clear();
        self.vocabulary.clear();
    }

    /// Merges learning data from an imported file, keeping the higher count for duplicates.
    pub fn merge(&mut self, other: Learning) {
        for incoming in other.corrections {
            if let Some(existing) = self.corrections.iter_mut().find(|c| {
                c.heard == incoming.heard && normalize_phrase(&c.intended) == normalize_phrase(&incoming.intended)
            }) {
                if incoming.count > existing.count {
                    existing.count = incoming.count;
                    existing.intended = incoming.intended;
                }
                existing.updated = existing.updated.max(incoming.updated);
            } else {
                self.corrections.push(incoming);
            }
        }
        self.prune_corrections();
        for (key, incoming) in other.vocabulary {
            match self.vocabulary.get_mut(&key) {
                Some(existing) if existing.count >= incoming.count => {
                    existing.updated = existing.updated.max(incoming.updated);
                }
                Some(existing) => *existing = incoming,
                None => {
                    self.vocabulary.insert(key, incoming);
                }
            }
        }
        self.prune_vocabulary();
    }

    /// Rewrites learned mishearings in a transcript, preferring the longest phrase.
    pub fn apply(&self, text: &str) -> String {
        if !self.enabled || self.corrections.is_empty() || text.trim().is_empty() {
            return text.to_owned();
        }
        let tokens = tokens(text);
        if tokens.is_empty() {
            return text.to_owned();
        }
        let mut index: std::collections::HashMap<&str, &Correction> =
            std::collections::HashMap::new();
        for correction in &self.corrections {
            match index.get(correction.heard.as_str()) {
                Some(existing) if existing.count >= correction.count => {}
                _ => {
                    index.insert(correction.heard.as_str(), correction);
                }
            }
        }
        let mut out = String::with_capacity(text.len() + 16);
        let mut cursor = 0usize;
        let mut i = 0usize;
        while i < tokens.len() {
            let max_len = MAX_MATCH_WORDS.min(tokens.len() - i);
            let mut matched = None;
            for len in (1..=max_len).rev() {
                let key = tokens[i..i + len]
                    .iter()
                    .map(|t| t.key.as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                if let Some(correction) = index.get(key.as_str()) {
                    matched = Some((len, *correction));
                    break;
                }
            }
            if let Some((len, correction)) = matched {
                out.push_str(&text[cursor..tokens[i].start]);
                out.push_str(&correction.intended);
                cursor = tokens[i + len - 1].end;
                i += len;
            } else {
                i += 1;
            }
        }
        out.push_str(&text[cursor..]);
        out
    }

    fn upsert_correction(&mut self, key: String, intended: String, now: u64) -> (bool, bool) {
        let intended_key = normalize_phrase(&intended);
        if let Some(existing) = self
            .corrections
            .iter_mut()
            .find(|c| c.heard == key && normalize_phrase(&c.intended) == intended_key)
        {
            existing.count += 1;
            existing.updated = now;
            existing.intended = intended;
            return (true, false);
        }
        self.corrections.push(Correction {
            heard: key,
            intended,
            count: 1,
            updated: now,
        });
        self.prune_corrections();
        (true, true)
    }

    /// Learns corrections by comparing what the microphone heard with the
    /// final transcript. Returns `(changed, newly created pairs)`.
    pub fn learn_pair(&mut self, heard: &str, intended: &str) -> (bool, Vec<(String, String)>) {
        if !self.enabled {
            return (false, Vec::new());
        }
        let heard_tokens = tokens(heard);
        let intended_tokens = tokens(intended);
        if heard_tokens.is_empty() || intended_tokens.is_empty() {
            return (false, Vec::new());
        }
        let stripped_heard = strip_leading(&heard_tokens);
        let stripped_intended = strip_leading(&intended_tokens);
        let (h, i) = if stripped_heard.is_empty() || stripped_intended.is_empty() {
            (heard_tokens.as_slice(), intended_tokens.as_slice())
        } else {
            (stripped_heard, stripped_intended)
        };
        if h.len() > MAX_DIFF_WORDS || i.len() > MAX_DIFF_WORDS {
            return (false, Vec::new());
        }
        let now = crate::memory::now();
        let mut changed = false;
        let mut created = Vec::new();
        for (removed, added) in diff_hunks(h, i) {
            let removed_phrase = removed
                .iter()
                .map(|&idx| h[idx].key.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let first = i[added[0]].start;
            let last = i[*added.last().unwrap()].end;
            let Some((key, value)) = clean_pair(&removed_phrase, &intended[first..last]) else {
                continue;
            };
            let (changed_now, created_now) = self.upsert_correction(key.clone(), value.clone(), now);
            changed |= changed_now;
            if created_now {
                created.push((key, value));
            }
        }
        (changed, created)
    }

    /// Learns word-level corrections from a voice-app fix such as a misheard
    /// command verb or app name ("oppen nosion" → "Open Notion"). Unlike
    /// `learn_pair`, the leading command verb is compared too, so recurring
    /// mishearings of "open"/"close" and app names are remembered gradually.
    pub fn learn_voice_fix(&mut self, heard: &str, intended: &str) -> (bool, Vec<(String, String)>) {
        if !self.enabled {
            return (false, Vec::new());
        }
        let heard = crate::cactus::clean_command(heard);
        if normalize_phrase(&heard) == normalize_phrase(intended) {
            return (false, Vec::new());
        }
        let h = tokens(&heard);
        let i = tokens(intended);
        if h.is_empty() || i.is_empty() {
            return (false, Vec::new());
        }
        let now = crate::memory::now();
        let mut changed = false;
        let mut created = Vec::new();
        if h.len() == i.len() {
            for (a, b) in h.iter().zip(i.iter()) {
                if a.key == b.key || same_token(&a.key, &b.key) {
                    continue;
                }
                let value = &intended[b.start..b.end];
                let Some((key, value)) = clean_pair(&a.key, value) else {
                    continue;
                };
                let (changed_now, created_now) =
                    self.upsert_correction(key.clone(), value.clone(), now);
                changed |= changed_now;
                if created_now {
                    created.push((key, value));
                }
            }
        } else if h.len() <= MAX_PHRASE_WORDS && i.len() <= MAX_PHRASE_WORDS {
            let removed = h
                .iter()
                .map(|t| t.key.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if let Some((key, value)) = clean_pair(&removed, intended) {
                let (changed_now, created_now) =
                    self.upsert_correction(key.clone(), value.clone(), now);
                changed |= changed_now;
                if created_now {
                    created.push((key, value));
                }
            }
        }
        (changed, created)
    }

    /// Adds a correction directly (Settings → Teach correction).
    pub fn add_explicit(&mut self, heard: &str, intended: &str) -> bool {
        let key = normalize_phrase(heard);
        let value = intended.trim().to_owned();
        let value_key = normalize_phrase(&value);
        if key.is_empty()
            || value.is_empty()
            || key == value_key
            || key.split(' ').count() > 6
            || value_key.split(' ').count() > 6
            || key.chars().count() > MAX_PHRASE_CHARS
            || value.chars().count() > MAX_PHRASE_CHARS
            || value.chars().any(char::is_control)
        {
            return false;
        }
        self.upsert_correction(key, value, crate::memory::now()).0
    }

    fn prune_corrections(&mut self) {
        while self.corrections.len() > MAX_CORRECTIONS {
            let Some(index) = self
                .corrections
                .iter()
                .enumerate()
                .min_by_key(|(_, c)| (c.count, c.updated))
                .map(|(i, _)| i)
            else {
                break;
            };
            self.corrections.remove(index);
        }
    }

    fn prune_vocabulary(&mut self) {
        while self.vocabulary.len() > MAX_VOCABULARY {
            let Some(key) = self
                .vocabulary
                .iter()
                .min_by_key(|(_, term)| (term.count, term.updated))
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            self.vocabulary.remove(&key);
        }
    }

    /// Records vocabulary from a successful command. `extras` are short
    /// argument phrases (such as the matched app name) worth reinforcing.
    pub fn observe(&mut self, text: &str, extras: &[String]) -> bool {
        if !self.enabled {
            return false;
        }
        let now = crate::memory::now();
        let mut candidates: Vec<String> = Vec::new();
        for token in tokens(text) {
            let key = token.key.as_str();
            let len = key.chars().count();
            if (3..=40).contains(&len)
                && !key.chars().all(|c| c.is_ascii_digit())
                && !is_function_word(key)
                && !is_command_word(key)
            {
                candidates.push(display_token(token.raw));
            }
        }
        for extra in extras {
            let value = extra.trim();
            let value_tokens = tokens(value);
            let key = normalize_phrase(value);
            if value.is_empty()
                || value.chars().count() > MAX_PHRASE_CHARS
                || value_tokens.is_empty()
                || value_tokens.len() > 6
                || value.contains(['\\', '/', ':', '\n', '\r'])
                || value.chars().any(char::is_control)
                || key.chars().count() < 2
                || key.split(' ').all(is_function_word)
                || key.split(' ').all(is_command_word)
            {
                continue;
            }
            candidates.push(
                value
                    .trim_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | '!' | '?'))
                    .to_owned(),
            );
        }
        let mut changed = false;
        let mut seen = HashSet::new();
        for candidate in candidates {
            let key = normalize_phrase(&candidate);
            if key.is_empty() || !seen.insert(key.clone()) {
                continue;
            }
            if let Some(term) = self.vocabulary.get_mut(&key) {
                term.count += 1;
                term.updated = now;
                term.term = candidate;
            } else {
                self.vocabulary.insert(
                    key,
                    Term {
                        term: candidate,
                        count: 1,
                        updated: now,
                    },
                );
            }
            changed = true;
        }
        if changed {
            self.prune_vocabulary();
        }
        changed
    }

    /// Top learned words/phrases plus corrected spellings, most useful first,
    /// for the speech model's keyword hints.
    pub fn keywords(&self, limit: usize) -> Vec<String> {
        if !self.enabled || limit == 0 {
            return Vec::new();
        }
        let mut entries: Vec<&Term> = self.vocabulary.values().collect();
        entries.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then(b.updated.cmp(&a.updated))
                .then(a.term.cmp(&b.term))
        });
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for term in entries {
            if out.len() >= limit {
                return out;
            }
            let key = normalize_phrase(&term.term);
            if !key.is_empty() && seen.insert(key) {
                out.push(term.term.clone());
            }
        }
        let mut corrections: Vec<&Correction> = self.corrections.iter().collect();
        corrections.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then(b.updated.cmp(&a.updated))
                .then(a.intended.cmp(&b.intended))
        });
        for correction in corrections {
            if out.len() >= limit {
                break;
            }
            let phrase = correction.intended.trim();
            let key = normalize_phrase(phrase);
            if !phrase.is_empty()
                && phrase.chars().count() <= MAX_PHRASE_CHARS
                && !key.is_empty()
                && seen.insert(key)
            {
                out.push(phrase.to_owned());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_learned_corrections_by_word_and_longest_phrase() {
        let mut learning = Learning::default();
        learning.add_explicit("breath", "Brave");
        learning.add_explicit("breath browser", "Brave browser");
        learning.add_explicit("notbook", "Notebook");
        learning.add_explicit("note pad", "Notepad");
        assert_eq!(
            learning.apply("open breath browser now"),
            "open Brave browser now"
        );
        assert_eq!(learning.apply("Open Breath."), "Open Brave.");
        assert_eq!(learning.apply("open breathe"), "open breathe");
        assert_eq!(learning.apply("open note pad"), "open Notepad");
        assert_eq!(learning.apply("open notbook"), "open Notebook");
        // Manually taught corrections can be up to six words long and still apply.
        assert!(learning.add_explicit("open the old note pad", "Notepad"));
        assert_eq!(learning.apply("open the old note pad"), "Notepad");
        assert_eq!(learning.apply("open the old note pad now"), "Notepad now");
    }

    #[test]
    fn learns_phrase_replacement_from_voice_diff() {
        let mut learning = Learning::default();
        let (changed, created) = learning.learn_pair("open breath browser", "Open Brave");
        assert!(changed);
        assert_eq!(
            created,
            vec![("breath browser".to_owned(), "Brave".to_owned())]
        );
        assert_eq!(learning.apply("open breath browser"), "open Brave");
        // Reinforcing the same correction bumps its count without duplicating it.
        let (changed, created) = learning.learn_pair("open breath browser", "Open Brave");
        assert!(changed);
        assert!(created.is_empty());
        assert_eq!(learning.corrections.len(), 1);
        assert_eq!(learning.corrections[0].count, 2);
    }

    #[test]
    fn ignores_leading_command_verbs_and_case_only_differences() {
        let mut learning = Learning::default();
        assert!(learning
            .learn_pair("launch crome", "Open Chrome")
            .1
            .iter()
            .any(|(h, i)| h == "crome" && i == "Chrome"));
        assert_eq!(learning.apply("open crome"), "open Chrome");
        let (changed, created) = learning.learn_pair("open brave", "Open Brave");
        assert!(!changed);
        assert!(created.is_empty());
        let (changed, _) = learning.learn_pair("scroll up", "scroll down");
        assert!(!changed);
    }

    #[test]
    fn observes_vocabulary_from_successful_commands() {
        let mut learning = Learning::default();
        assert!(learning.observe(
            "open NeedleDive and search project for egui widgets",
            &["NeedleDive".to_owned()],
        ));
        assert!(learning.vocabulary.contains_key("needledive"));
        assert!(learning.vocabulary.contains_key("egui"));
        assert!(learning.vocabulary.contains_key("widgets"));
        for filtered in ["open", "search", "project", "for", "and", "the"] {
            assert!(!learning.vocabulary.contains_key(filtered));
        }
        assert_eq!(learning.vocabulary["needledive"].count, 1);
        learning.observe("open NeedleDive", &[]);
        assert_eq!(learning.vocabulary["needledive"].count, 2);
        let keywords = learning.keywords(10);
        assert_eq!(keywords.first().map(String::as_str), Some("NeedleDive"));
        assert!(learning.keywords(1).len() == 1);
    }

    #[test]
    fn disabled_learning_neither_applies_nor_records() {
        let mut learning = Learning::default();
        learning.add_explicit("breath", "Brave");
        learning.enabled = false;
        assert_eq!(learning.apply("open breath"), "open breath");
        assert!(!learning.learn_pair("open crome", "Open Chrome").0);
        assert!(!learning.observe("open Chrome widgets", &[]));
        assert!(learning.keywords(10).is_empty());
    }

    #[test]
    fn merges_imported_learning() {
        let mut a = Learning::default();
        a.add_explicit("breath", "Brave");
        a.observe("open Brave browser", &[]);
        let mut b = Learning::default();
        b.add_explicit("breath", "Brave");
        b.add_explicit("notbook", "Notebook");
        b.observe("open Notebook", &[]);
        a.merge(b);
        assert_eq!(a.corrections.len(), 2);
        assert!(a.corrections.iter().any(|c| c.heard == "notbook"));
        assert!(a.vocabulary.contains_key("notebook"));
        assert_eq!(a.apply("open notbook"), "open Notebook");
    }

    #[test]
    fn learns_word_level_voice_fixes_including_command_verbs() {
        let mut learning = Learning::default();
        let (changed, created) = learning.learn_voice_fix("oppen nosion", "Open Notion");
        assert!(changed);
        assert_eq!(created.len(), 2);
        assert_eq!(learning.apply("oppen nosion"), "Open Notion");
        // Repeating the same mishearing only bumps the existing counts.
        let (changed, created) = learning.learn_voice_fix("oppen nosion", "Open Notion");
        assert!(changed);
        assert!(created.is_empty());
        assert_eq!(
            learning
                .corrections
                .iter()
                .find(|c| c.heard == "oppen")
                .map(|c| c.count),
            Some(2)
        );
        // Different word counts fall back to a whole-phrase correction.
        let mut phrase = Learning::default();
        let (changed, created) = phrase.learn_voice_fix("ope the notion", "Open Notion");
        assert!(changed);
        assert_eq!(created.len(), 1);
        assert_eq!(phrase.apply("ope the notion"), "Open Notion");
        // Case or punctuation-only differences are not learned.
        let mut quiet = Learning::default();
        assert_eq!(
            quiet.learn_voice_fix("open notion", "Open notion"),
            (false, Vec::new())
        );
        quiet.enabled = false;
        assert_eq!(
            quiet.learn_voice_fix("oppen nosion", "Open Notion"),
            (false, Vec::new())
        );
    }

    #[test]
    fn persists_and_reloads_learning() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("learning.json");
        let mut learning = Learning::default();
        learning.learn_pair("open crome", "Open Chrome");
        learning.observe("open Chrome docs.rs widgets", &["docs.rs".to_owned()]);
        learning.save(&path).unwrap();
        let loaded = Learning::load(&path);
        assert_eq!(loaded.corrections, learning.corrections);
        assert_eq!(loaded.vocabulary.len(), learning.vocabulary.len());
        assert_eq!(loaded.apply("open crome"), "open Chrome");
        assert!(loaded.keywords(5).iter().any(|k| k == "docs.rs"));
    }
}
