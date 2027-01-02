use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

const TOOLS: &str = include_str!("../assets/tools.json");

#[derive(Clone, Debug, PartialEq)]
pub enum Proposal {
    Calculator,
    Notepad,
    Application(String),
    Close(String),
    Resize {
        target: Option<String>,
        action: String,
    },
    Click(String),
    PressKey(String),
    TypeText {
        target: Option<String>,
        text: String,
    },
    Project,
    Folder(String),
    File(String),
    Website(String),
    Settings,
    SettingsPage(String),
    Search(String),
    Screen,
    Scroll(bool),
    Remember(String),
    Focus(String),
    Undo,
    Reopen(String),
    Volume(String),
    Media(String),
    Lock,
    Copy,
    Paste,
    Remind { seconds: u64, text: String },
    RunRoutine(String),
    PlayMusic(String),
    FillForm { overwrite: bool },
    ProfileUpdate { field: String, value: Option<String> },
    /// Several commands spoken in one request, e.g. "type C and click enter".
    Chain(Vec<Proposal>),
}
impl Proposal {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Calculator | Self::Notepad | Self::Application(_) => "open_application",
            Self::Close(_) => "close_application",
            Self::Resize { .. } => "resize_window",
            Self::Click(_) => "click_element",
            Self::PressKey(_) => "press_key",
            Self::TypeText { .. } => "type_text",
            Self::Project => "open_project",
            Self::Folder(_) => "open_folder",
            Self::File(_) => "open_file",
            Self::Website(_) => "open_website",
            Self::Settings | Self::SettingsPage(_) => "open_settings",
            Self::Search(_) => "search_project",
            Self::Screen => "read_screen",
            Self::Scroll(_) => "scroll_screen",
            Self::Remember(_) => "remember_fact",
            Self::Focus(_) => "focus_window",
            Self::Undo => "undo_action",
            Self::Reopen(_) => "reopen_application",
            Self::Volume(_) => "volume_control",
            Self::Media(_) => "media_control",
            Self::Lock => "lock_pc",
            Self::Copy => "copy_clipboard",
            Self::Paste => "paste_clipboard",
            Self::Remind { .. } => "remind_me",
            Self::RunRoutine(_) => "run_routine",
            Self::PlayMusic(_) => "play_music",
            Self::FillForm { .. } => "fill_form",
            Self::ProfileUpdate { .. } => "update_profile",
            Self::Chain(_) => "chain",
        }
    }
    pub fn argument(&self) -> Option<&str> {
        match self {
            Self::Calculator => Some("Calculator"),
            Self::Notepad => Some("Notepad"),
            Self::Application(s)
            | Self::Close(s)
            | Self::Folder(s)
            | Self::File(s)
            | Self::Website(s)
            | Self::Search(s)
            | Self::Remember(s)
            | Self::Focus(s)
            | Self::Reopen(s)
            | Self::Volume(s)
            | Self::Media(s)
            | Self::RunRoutine(s)
            | Self::PlayMusic(s)
            | Self::PressKey(s) => Some(s),
            Self::ProfileUpdate { field, .. } => Some(field),
            Self::Remind { text, .. } => Some(text),
            Self::Resize { action, .. } => Some(action),
            Self::Click(s) => Some(s),
            Self::TypeText { text, .. } => Some(text),
            Self::Scroll(true) => Some("down"),
            Self::Scroll(false) => Some("up"),
            _ => None,
        }
    }
    pub fn label(&self) -> String {
        match self {
            Self::Calculator => "Open Calculator".into(),
            Self::Notepad => "Open Notepad".into(),
            Self::Application(s) => format!("Open application: {s}"),
            Self::Close(s) => format!("Close application: {s}"),
            Self::Resize {
                target: Some(t),
                action,
            } => format!("Resize window ({t}): {action}"),
            Self::Resize {
                target: None,
                action,
            } => format!("Resize active window: {action}"),
            Self::Click(name) => format!("Click element: {name}"),
            Self::PressKey(keys) => format!("Press {}", crate::system::key_display(keys)),
            Self::TypeText {
                target: Some(t),
                text,
            } => format!("Type into “{t}”: {text}"),
            Self::TypeText { target: None, text } => format!("Type into focused box: {text}"),
            Self::Project => "Open the selected project folder".into(),
            Self::Folder(s) => format!("Open folder: {s}"),
            Self::File(s) => format!("Open file: {s}"),
            Self::Website(s) => format!("Open website: {s}"),
            Self::Settings => "Open Windows Settings".into(),
            Self::SettingsPage(page) => format!("Open Windows {page} settings"),
            Self::Search(s) => format!("Find project files: {s}"),
            Self::Screen => "Read the primary screen in 3 seconds".into(),
            Self::Scroll(down) => format!("Scroll {}", if *down { "down" } else { "up" }),
            Self::Remember(s) => format!("Remember this fact?\n{s}"),
            Self::Focus(s) => format!("Switch to window: {s}"),
            Self::Undo => "Undo the last action".into(),
            Self::Reopen(s) => format!("Reopen application: {s}"),
            Self::Volume(action) => format!("Volume: {action}"),
            Self::Media(action) => format!("Media: {action}"),
            Self::Lock => "Lock Windows".into(),
            Self::Copy => "Copy the selection (Ctrl+C)".into(),
            Self::Paste => "Paste the clipboard (Ctrl+V)".into(),
            Self::Remind { seconds, text } => {
                format!("Remind in {}: {text}", format_duration(*seconds))
            }
            Self::RunRoutine(name) => format!("Run routine: {name}"),
            Self::PlayMusic(query) => format!("Play music: {query}"),
            Self::FillForm { overwrite: true } => "Fill the form (overwrite existing text)".into(),
            Self::FillForm { overwrite: false } => "Fill the form".into(),
            Self::ProfileUpdate {
                field,
                value: Some(_),
            } => format!("Update personal profile: {field}"),
            Self::ProfileUpdate {
                field,
                value: None,
            } => format!("Forget personal profile detail: {field}"),
            Self::Chain(steps) => steps
                .iter()
                .map(Proposal::label)
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }
    pub fn routine_name(&self) -> Option<String> {
        match self {
            Self::Calculator => Some("calculator".into()),
            Self::Notepad => Some("notepad".into()),
            Self::Application(s) => Some(format!("app:{s}")),
            Self::Close(s) => Some(format!("close:{s}")),
            Self::Resize { target, action } => Some(format!(
                "resize:{}|{action}",
                target.as_deref().unwrap_or("")
            )),
            Self::Project => Some("project".into()),
            Self::Website(s) => Some(format!("web:{s}")),
            Self::Settings => Some("settings".into()),
            Self::SettingsPage(p) => Some(format!("settings:{p}")),
            Self::Scroll(true) => Some("scroll:down".into()),
            Self::Scroll(false) => Some("scroll:up".into()),
            Self::Click(s) => Some(format!("click:{s}")),
            Self::PressKey(s) => Some(format!("key:{s}")),
            Self::Focus(s) => Some(format!("focus:{s}")),
            Self::Reopen(s) => Some(format!("reopen:{s}")),
            Self::Volume(a) => Some(format!("volume:{a}")),
            Self::Media(a) => Some(format!("media:{a}")),
            Self::Copy => Some("copy".into()),
            Self::Paste => Some("paste".into()),
            _ => None,
        }
    }
    pub fn from_routine(name: &str) -> Option<Self> {
        match name {
            "calculator" => Some(Self::Calculator),
            "notepad" => Some("notepad").map(|_| Self::Notepad),
            "project" => Some(Self::Project),
            "settings" => Some(Self::Settings),
            "scroll:down" => Some(Self::Scroll(true)),
            "scroll:up" => Some(Self::Scroll(false)),
            "copy" => Some(Self::Copy),
            "paste" => Some(Self::Paste),
            _ => {
                if let Some(s) = name.strip_prefix("app:") {
                    Some(Self::Application(s.to_owned()))
                } else if let Some(s) = name.strip_prefix("close:") {
                    Some(Self::Close(s.to_owned()))
                } else if let Some(s) = name.strip_prefix("resize:") {
                    let (t, a) = s.split_once('|')?;
                    Some(Self::Resize {
                        target: (!t.is_empty()).then(|| t.to_owned()),
                        action: a.to_owned(),
                    })
                } else if let Some(s) = name.strip_prefix("web:") {
                    Some(Self::Website(s.to_owned()))
                } else if let Some(s) = name.strip_prefix("settings:") {
                    Some(Self::SettingsPage(s.to_owned()))
                } else if let Some(s) = name.strip_prefix("click:") {
                    Some(Self::Click(s.to_owned()))
                } else if let Some(s) = name.strip_prefix("key:") {
                    Some(Self::PressKey(s.to_owned()))
                } else if let Some(s) = name.strip_prefix("focus:") {
                    Some(Self::Focus(s.to_owned()))
                } else if let Some(s) = name.strip_prefix("reopen:") {
                    Some(Self::Reopen(s.to_owned()))
                } else if let Some(s) = name.strip_prefix("volume:") {
                    Some(Self::Volume(s.to_owned()))
                } else if let Some(s) = name.strip_prefix("media:") {
                    Some(Self::Media(s.to_owned()))
                } else {
                    None
                }
            }
        }
    }
}
fn normalized(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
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

/// Finds the wake phrase at the start of a word and returns the remainder.
/// Separators inside the phrase are ignored, and longer wake words tolerate
/// small mishearings ("need to dive", "needle live", "need a dive") while
/// extra trailing letters such as "needlediver" are still rejected.
pub fn wake_word_match(transcript: &str, wake_word: &str) -> Option<String> {
    let target: Vec<char> = wake_word
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    if target.is_empty() {
        return None;
    }
    struct Word {
        letters: Vec<char>,
        end: usize,
    }
    let mut words: Vec<Word> = Vec::new();
    let mut current: Option<Word> = None;
    for (idx, c) in transcript.char_indices() {
        if c.is_alphanumeric() {
            let word = current.get_or_insert(Word {
                letters: Vec::new(),
                end: idx,
            });
            word.letters.extend(c.to_lowercase());
            word.end = idx + c.len_utf8();
        } else if let Some(word) = current.take() {
            words.push(word);
        }
    }
    if let Some(word) = current {
        words.push(word);
    }
    let max_words = target.len() + 2;
    for i in 0..words.len() {
        let mut combined: Vec<char> = Vec::new();
        for (offset, word) in words[i..].iter().take(max_words).enumerate() {
            combined.extend_from_slice(&word.letters);
            if combined.len().abs_diff(target.len()) > 2 {
                if combined.len() > target.len() + 2 {
                    break;
                }
                continue;
            }
            let distance = levenshtein(&combined, &target);
            let allowed = if distance == 0 {
                0
            } else if offset == 0 {
                // Single-word mishearings are only accepted without extra trailing letters.
                if target.len() >= 6 && combined.len() <= target.len() && distance <= 1 {
                    1
                } else {
                    0
                }
            } else if target.len() >= 10 {
                2
            } else if target.len() >= 6 {
                1
            } else {
                0
            };
            if distance <= allowed {
                let rest = transcript[word.end..]
                    .trim_start_matches(|c: char| !c.is_alphanumeric() && c != '\\' && c != '/')
                    .trim();
                return Some(rest.to_owned());
            }
        }
    }
    None
}
fn mentioned(request: &str, value: &str) -> bool {
    let request = format!(" {} ", normalized(request));
    let value = normalized(value);
    !value.is_empty() && request.contains(&format!(" {value} "))
}
/// Splits a request into separate commands at "and", "then", "and then" (or
/// comma forms) when the part after the connector starts an action the router
/// understands. Free-form names containing "and" ("play Simon and Garfunkel",
/// "type rock and roll") stay in one piece because the text after the
/// connector is not an action.
pub(crate) fn split_command_chain(request: &str) -> Vec<String> {
    const MAX_STEPS: usize = 8;
    let text = request.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let words = chain_words(text);
    for i in 1..words.len() {
        let word = words[i].2;
        let prev_is_and = i > 0 && words[i - 1].2.eq_ignore_ascii_case("and");
        let next_is_then = words
            .get(i + 1)
            .is_some_and(|w| w.2.eq_ignore_ascii_case("then"));
        let (sep_start, sep_end, consumed) =
            if word.eq_ignore_ascii_case("and") && next_is_then {
                (words[i].0, words[i + 1].1, 2)
            } else if word.eq_ignore_ascii_case("then") && prev_is_and {
                // Already handled together with the preceding "and".
                continue;
            } else if word.eq_ignore_ascii_case("and") || word.eq_ignore_ascii_case("then") {
                (words[i].0, words[i].1, 1)
            } else {
                continue;
            };
        if i + consumed >= words.len() {
            continue;
        }
        let left = text[..sep_start]
            .trim_end()
            .trim_end_matches(|c: char| matches!(c, ',' | ';' | ':'))
            .trim_end();
        let right = text[sep_end..].trim_start();
        if left.is_empty() || right.is_empty() || route(left).is_none() {
            continue;
        }
        let rest = split_command_chain(right);
        if rest.is_empty() || route(&rest[0]).is_none() {
            continue;
        }
        let mut parts = Vec::with_capacity(rest.len() + 1);
        parts.push(left.to_owned());
        parts.extend(rest);
        if parts.len() <= MAX_STEPS && parts.iter().all(|p| route(p).is_some()) {
            return parts;
        }
    }
    vec![text.to_owned()]
}

/// Whitespace-separated words with byte offsets and punctuation-trimmed tokens.
fn chain_words(text: &str) -> Vec<(usize, usize, &str)> {
    let mut words = Vec::new();
    let mut start = None;
    for (i, ch) in text.char_indices() {
        if ch.is_whitespace() {
            if let Some(s) = start.take() {
                words.push((s, i, &text[s..i]));
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        words.push((s, text.len(), &text[s..]));
    }
    for word in words.iter_mut() {
        word.2 = word.2.trim_matches(|c: char| !c.is_alphanumeric());
    }
    words
}

pub(crate) fn clean_command(request: &str) -> String {
    let is_hesitation = |word: &str| {
        let bare = word
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        !word.contains(['\\', '/', ':'])
            && matches!(
                bare.as_str(),
                "um" | "uh" | "uhh" | "umm" | "ah" | "ahh" | "er" | "erm" | "hmm" | "hm" | "eh"
            )
    };
    let joined = request
        .split_whitespace()
        .filter(|w| !is_hesitation(w))
        .collect::<Vec<_>>()
        .join(" ");
    let mut text = joined
        .trim()
        .trim_start_matches(|c: char| matches!(c, ',' | '.' | ';' | ':'))
        .trim();
    loop {
        let mut stripped = false;
        for prefix in [
            "please",
            "can you",
            "could you",
            "would you",
            "would you mind",
            "will you",
            "can i",
            "could i",
            "may i",
            "i would like you to",
            "i would like to",
            "i'd like you to",
            "i'd like to",
            "id like to",
            "i want you to",
            "i want to",
            "i need to",
            "i wanna",
            "let me",
            "let us",
            "let's",
            "lets",
            "go ahead and",
            "do me a favor and",
            "kindly",
            "needledive",
            "needle dive",
            "jarvis",
            "jarvik",
            "hey",
            "okay",
            "ok",
            "well",
            "so",
            "like",
            "just",
            "actually",
            "basically",
        ] {
            if text
                .get(..prefix.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
                && text[prefix.len()..].starts_with(|c: char| {
                    c.is_whitespace() || matches!(c, ',' | '.' | ';' | ':')
                })
            {
                text = text[prefix.len()..]
                    .trim_start_matches(|c: char| matches!(c, ',' | '.' | ';' | ':' | ' '))
                    .trim_start();
                stripped = true;
                break;
            }
        }
        if !stripped {
            break;
        }
    }
    let mut owned = text.to_owned();
    loop {
        let next = {
            let trimmed = owned.trim_end_matches(|c: char| {
                matches!(c, '.' | ',' | '?' | '!' | ';' | ':') || c.is_whitespace()
            });
            let mut found = None;
            for suffix in [
                "right now",
                "thank you",
                "for me",
                "please",
                "thanks",
                "will you",
                "as well",
                "okay",
                "now",
                "ok",
            ] {
                let Some(cut) = trimmed.len().checked_sub(suffix.len()) else {
                    continue;
                };
                if cut == 0
                    || !trimmed.is_char_boundary(cut)
                    || !trimmed[cut..].eq_ignore_ascii_case(suffix)
                {
                    continue;
                }
                let head = &trimmed[..cut];
                if !head.ends_with(|c: char| {
                    c.is_whitespace() || matches!(c, ',' | '.' | ';' | ':')
                }) {
                    continue;
                }
                let rest = head
                    .trim_end_matches(|c: char| {
                        c.is_whitespace() || matches!(c, ',' | '.' | ';' | ':')
                    })
                    .trim();
                if !rest.is_empty() {
                    found = Some(rest.to_owned());
                    break;
                }
            }
            found
        };
        match next {
            Some(next) => owned = next,
            None => break,
        }
    }
    owned
}
fn route(request: &str) -> Option<&'static str> {
    let cleaned = clean_command(request);
    let n = normalized(&cleaned);
    let starts = |s: &str| n == s || n.starts_with(&format!("{s} "));
    let has = |s: &str| mentioned(request, s);
    let dont_forget = starts("don t forget")
        || starts("do not forget")
        || starts("dont forget")
        || starts("never forget");
    if starts("cancel")
        || (!dont_forget
            && ["do not", "don t", "never", "not open"]
                .iter()
                .any(|s| has(s)))
    {
        return None;
    }
    if (starts("fill") || starts("autofill") || starts("auto fill") || starts("auto-fill") || starts("complete"))
        && (has("form") || has("details") || has("fields"))
    {
        return Some("fill_form");
    }
    if parse_profile_update(&cleaned).is_some() {
        return Some("update_profile");
    }
    if starts("remember")
        || starts("note that")
        || starts("keep in mind")
        || starts("make a note")
        || starts("save this")
        || starts("note this")
        || dont_forget
    {
        return Some("remember_fact");
    }
    if starts("undo") || starts("revert") || starts("take that back") || starts("take back that") {
        return Some("undo_action");
    }
    if starts("reopen")
        || starts("re-open")
        || starts("open again")
        || (starts("open") && has("again"))
        || (starts("restart")
            && !has("computer")
            && !has("pc")
            && !has("system")
            && !has("windows"))
    {
        return Some("reopen_application");
    }
    if starts("remind")
        || starts("set a reminder")
        || starts("set reminder")
        || starts("set a timer")
        || starts("set timer")
        || starts("start a timer")
        || starts("timer")
        || starts("set an alarm")
        || starts("alarm")
    {
        return Some("remind_me");
    }
    if starts("run routine") || starts("start routine") || starts("play routine") {
        return Some("run_routine");
    }
    if starts("lock")
        && (n == "lock"
            || has("computer")
            || has("pc")
            || has("screen")
            || has("windows")
            || has("workstation")
            || has("it"))
    {
        return Some("lock_pc");
    }
    if n == "mute"
        || n == "unmute"
        || starts("mute")
        || starts("unmute")
        || starts("volume")
        || starts("turn up the volume")
        || starts("turn down the volume")
        || starts("turn the volume")
        || starts("turn the sound")
        || starts("turn it up")
        || starts("turn it down")
        || starts("turn up")
        || starts("turn down")
        || starts("make it louder")
        || starts("make it quieter")
        || starts("make it softer")
        || starts("increase the volume")
        || starts("decrease the volume")
        || starts("raise the volume")
        || starts("lower the volume")
        || starts("pump up")
        || starts("pump down")
        || starts("bump up")
        || starts("bump down")
        || starts("crank up")
        || starts("crank down")
        || starts("sound up")
        || starts("sound down")
        || starts("louder")
        || starts("quieter")
        || starts("softer")
    {
        return Some("volume_control");
    }
    if first_video_request(request).is_some() {
        return Some("click_element");
    }
    if starts("play") && play_query(&cleaned).is_some() {
        return Some("play_music");
    }
    if starts("play")
        || starts("pause")
        || starts("resume")
        || starts("skip")
        || starts("next track")
        || starts("next song")
        || starts("next video")
        || starts("next one")
        || starts("previous track")
        || starts("previous song")
        || starts("previous video")
        || starts("previous one")
        || starts("prev track")
        || starts("prev song")
        || starts("prev video")
        || starts("go back a")
        || starts("go to next")
        || starts("go to previous")
        || starts("go to the next")
        || starts("go to the previous")
        || starts("go to the prev")
        || starts("move to next")
        || starts("move to previous")
        || starts("move to the next")
        || starts("move to the previous")
        || starts("skip this")
        || starts("fast forward")
        || starts("rewind")
        || starts("stop music")
        || starts("stop playback")
        || starts("stop the music")
        || starts("stop this")
    {
        return Some("media_control");
    }
    if n == "copy"
        || starts("copy that")
        || starts("copy the selection")
        || starts("copy selection")
    {
        return Some("copy_clipboard");
    }
    if n == "paste"
        || starts("paste that")
        || starts("paste it")
        || starts("paste the clipboard")
        || starts("paste clipboard")
    {
        return Some("paste_clipboard");
    }
    if starts("switch over to")
        || starts("switch to")
        || starts("focus")
        || starts("activate")
        || starts("jump to")
        || starts("go back to")
        || starts("return to")
        || starts("change to")
        || (starts("bring") && (has("front") || has("to front") || has("to the front")))
    {
        return Some("focus_window");
    }
    if (starts("make") || starts("set")) && (has("full screen") || has("fullscreen")) {
        return Some("resize_window");
    }
    if starts("snap")
        || ((starts("put") || starts("move") || starts("send"))
            && (has("window")
                || has("left")
                || has("right")
                || has("monitor")
                || has("half")
                || has("side")
                || has("screen")))
    {
        return Some("resize_window");
    }
    if (starts("scroll")
        || starts("page up")
        || starts("page down")
        || starts("move down the page")
        || starts("move up the page")
        || starts("move down the screen")
        || starts("move up the screen"))
        && (has("up")
            || has("down")
            || has("top")
            || has("bottom")
            || has("higher")
            || has("lower"))
        && !mentioned(request, "and")
    {
        return Some("scroll_screen");
    }
    let close_verb = starts("close")
        || starts("close down")
        || starts("quit")
        || starts("exit")
        || starts("shut down")
        || starts("shut")
        || starts("terminate")
        || starts("kill");
    let shut_pc = (starts("shut down") || starts("shut"))
        && (has("computer")
            || has("pc")
            || has("system")
            || has("windows")
            || has("laptop")
            || has("machine"));
    if close_verb && !shut_pc && !mentioned(request, "and") {
        return Some("close_application");
    }
    if (starts("maximize")
        || starts("minimize")
        || starts("restore")
        || starts("resize"))
        && !mentioned(request, "and")
    {
        return Some("resize_window");
    }
    if (starts("click")
        || starts("press")
        || starts("tap")
        || starts("hit")
        || ((starts("select") || starts("choose") || starts("pick"))
            && (has("option")
                || has("choice")
                || has("answer")
                || has("button")
                || has("tab")
                || has("link")
                || has("item")
                || has("menu")
                || has("box")
                || has("checkbox")
                || has("radio"))))
        && !mentioned(request, "and")
    {
        // "click on C" / "click the C option" names a visible quiz or form
        // option; "click A" / "click C" / "click on the C key" stays a key press.
        let option_tail = |rest: &str| -> bool {
            let mut single = 0usize;
            let mut words = 0usize;
            for word in rest.split_whitespace() {
                words += 1;
                if word.chars().count() == 1 && word.chars().all(|c| c.is_ascii_alphanumeric()) {
                    single += 1;
                } else if !matches!(
                    word,
                    "the" | "option" | "options" | "choice" | "choices" | "answer"
                        | "button" | "buttons" | "please"
                ) {
                    return false;
                }
            }
            words > 0 && single == 1 && !has("key")
        };
        let option_click = n
            .strip_prefix("click on ")
            .or_else(|| n.strip_prefix("click the "))
            .is_some_and(option_tail)
            || n.strip_prefix("select ")
                .or_else(|| n.strip_prefix("choose "))
                .or_else(|| n.strip_prefix("pick "))
                .map(|rest| rest.strip_prefix("the ").unwrap_or(rest))
                .is_some_and(option_tail);
        if option_click {
            return Some("click_element");
        }
        if crate::system::parse_key_speech(request).is_some() {
            return Some("press_key");
        }
        if starts("hit") {
            return None;
        }
        return Some("click_element");
    }
    let type_verb = starts("type")
        || starts("write")
        || (starts("enter") && n != "enter")
        || (starts("put")
            && (has("box")
                || has("field")
                || has("input")
                || has("search")
                || has("bar")));
    if (type_verb || starts("in the") || starts("in "))
        && (type_verb || has("type") || has("write") || has("enter"))
    {
        return Some("type_text");
    }
    if (starts("search") || starts("find") || starts("look for") || starts("locate"))
        && (has("project")
            || has("workspace")
            || has("files")
            || has("file")
            || has("folder")
            || has("folders")
            || has("directory"))
    {
        return Some("search_project");
    }
    if (starts("read")
        || starts("describe")
        || starts("scan")
        || starts("look at")
        || starts("check")
        || starts("show")
        || starts("see")
        || starts("what is on")
        || starts("what s on")
        || starts("whats on")
        || starts("what can you see")
        || starts("what do you see")
        || starts("tell me what is on")
        || starts("tell me what s on"))
        && has("screen")
    {
        return Some("read_screen");
    }
    if !(starts("open")
        || starts("launch")
        || starts("start")
        || starts("bring up")
        || starts("pull up")
        || starts("boot up")
        || starts("run")
        || starts("fire up")
        || starts("show")
        || starts("reveal")
        || starts("browse")
        || starts("view")
        || starts("visit")
        || starts("go to")
        || starts("take me to")
        || starts("navigate to"))
    {
        return None;
    }
    if has("settings") || has("preferences") || has("control panel") {
        return Some("open_settings");
    }
    if (has("project") || has("workspace") || has("repo") || has("repository"))
        && !has("file")
        && !has("files")
    {
        return Some("open_project");
    }
    let lower = request.to_lowercase();
    if starts("visit")
        || starts("go to")
        || starts("take me to")
        || starts("browse to")
        || starts("navigate to")
        || ["https://", "http://", ".com", ".org", ".net", ".io", ".dev"]
            .iter()
            .any(|s| lower.contains(s))
    {
        return Some("open_website");
    }
    if has("folder") || has("directory") {
        return Some("open_folder");
    }
    if has("file")
        || [".md", ".txt", ".pdf", ".rs", ".docx", ".csv"]
            .iter()
            .any(|s| lower.contains(s))
    {
        return Some("open_file");
    }
    Some("open_application")
}
fn number_word(word: &str) -> Option<u32> {
    word.parse::<u32>().ok().or(match word {
        "zero" => Some(0),
        "one" => Some(1),
        "two" | "second" => Some(2),
        "three" | "third" => Some(3),
        "four" | "fourth" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        "seven" => Some(7),
        "eight" => Some(8),
        "nine" => Some(9),
        "ten" => Some(10),
        "fifteen" => Some(15),
        "twenty" => Some(20),
        "thirty" => Some(30),
        "forty" => Some(40),
        "fortyfive" | "forty-five" => Some(45),
        "sixty" => Some(60),
        "ninety" => Some(90),
        _ => None,
    })
}
fn unit_seconds(unit: &str) -> Option<u64> {
    match unit {
        "s" | "sec" | "secs" | "second" | "seconds" => Some(1),
        "m" | "min" | "mins" | "minute" | "minutes" => Some(60),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some(3600),
        "d" | "day" | "days" => Some(86400),
        _ => None,
    }
}
fn compact_duration(token: &str) -> Option<(u32, u64)> {
    let digits = token
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .count();
    if digits == 0 || digits == token.len() {
        return None;
    }
    let n: u32 = token[..digits].parse().ok()?;
    let secs = unit_seconds(&token[digits..])?;
    Some((n, secs))
}
fn word_spans(s: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in s.char_indices() {
        if c.is_whitespace() {
            if let Some(st) = start.take() {
                out.push((st, i, &s[st..i]));
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(st) = start {
        out.push((st, s.len(), &s[st..]));
    }
    out
}
/// Parses reminders such as "remind me in 10 minutes to stretch", "set a timer for 5m"
/// or "remind me to call mom in 1 hour". Returns (seconds, text).
fn parse_reminder(request: &str) -> Option<(u64, String)> {
    let cleaned = clean_command(request);
    let spans = word_spans(&cleaned);
    let toks: Vec<String> = spans
        .iter()
        .map(|(_, _, w)| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .collect();
    let mut total: u64 = 0;
    let mut consumed = vec![false; toks.len()];
    let mut found = false;
    let mut i = 0;
    while i < toks.len() {
        let tok = toks[i].as_str();
        if found && matches!(tok, "to" | "about" | "that" | "saying") {
            // Everything after this marker is reminder text, not a duration.
            break;
        }
        if let Some((n, secs)) = compact_duration(tok) {
            total = total.saturating_add((n as u64).saturating_mul(secs));
            consumed[i] = true;
            found = true;
            i += 1;
            continue;
        }
        if tok == "half" {
            let next = if matches!(toks.get(i + 1).map(String::as_str), Some("a" | "an")) {
                i + 2
            } else {
                i + 1
            };
            if let Some(secs) = toks.get(next).and_then(|t| unit_seconds(t)) {
                total = total.saturating_add(secs / 2);
                for slot in consumed.iter_mut().take(next + 1).skip(i) {
                    *slot = true;
                }
                found = true;
                i = next + 1;
                continue;
            }
        }
        if matches!(tok, "a" | "an") {
            if let Some(secs) = toks.get(i + 1).and_then(|t| unit_seconds(t)) {
                total = total.saturating_add(secs);
                consumed[i] = true;
                consumed[i + 1] = true;
                found = true;
                i += 2;
                continue;
            }
        }
        if let Some(n) = number_word(tok) {
            if let Some(secs) = toks.get(i + 1).and_then(|t| unit_seconds(t)) {
                total = total.saturating_add((n as u64).saturating_mul(secs));
                consumed[i] = true;
                consumed[i + 1] = true;
                found = true;
                i += 2;
                continue;
            }
        }
        i += 1;
    }
    if !found || total == 0 || total > 7 * 24 * 3600 {
        return None;
    }
    let first = consumed.iter().position(|c| *c)?;
    let last = consumed.iter().rposition(|c| *c).unwrap_or(first);
    let preps = ["in", "for", "at", "after", "by", "within"];
    let mut text = String::new();
    // "… in 10 minutes to stretch" / "… about X"
    if let Some(k) = (last + 1..toks.len()).find(|&k| {
        matches!(toks[k].as_str(), "to" | "about" | "that" | "saying")
    }) {
        let start_word = (k + 1..toks.len()).find(|&j| !matches!(toks[j].as_str(), "say" | "to"));
        if let Some(start_word) = start_word {
            text = cleaned[spans[start_word].0..].trim().to_owned();
        }
    }
    if text.is_empty() {
        // "remind me to stretch in 10 minutes"
        if let Some(k) = (0..first).rev().find(|&k| matches!(toks[k].as_str(), "to" | "about")) {
            let start_word = k + 1;
            let mut end_word = first;
            while end_word > start_word && preps.contains(&toks[end_word - 1].as_str()) {
                end_word -= 1;
            }
            if end_word > start_word {
                text = cleaned[spans[start_word].0..spans[end_word - 1].1]
                    .trim()
                    .to_owned();
            }
        }
    }
    let text: String = text
        .trim_end_matches(['.', ',', '?', '!'])
        .trim()
        .chars()
        .take(200)
        .collect();
    let text = if text.is_empty() {
        "Reminder".to_owned()
    } else {
        text
    };
    Some((total, text))
}
pub(crate) fn format_duration(total: u64) -> String {
    let mut parts = Vec::new();
    let mut rest = total;
    for (unit, name) in [
        (86400u64, "day"),
        (3600, "hour"),
        (60, "minute"),
        (1, "second"),
    ] {
        let n = rest / unit;
        if n > 0 {
            parts.push(format!("{n} {name}{}", if n == 1 { "" } else { "s" }));
            rest %= unit;
        }
    }
    if parts.is_empty() {
        "0 seconds".into()
    } else {
        parts.join(" ")
    }
}
/// Parses placement phrases such as "to the left", "to the right half",
/// "to the next monitor" or "to monitor 2" at the end of a request.
/// Returns the target words (before the phrase) and the placement value.
fn parse_placement(rest: &str) -> Option<(Option<String>, String)> {
    let t = rest.trim().trim_end_matches(['.', ',', '?', '!']).trim();
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let mut start = None;
    let mut placement: Option<String> = None;
    'outer: for i in 0..lower.len() {
        match lower[i].as_str() {
            "left" | "right" => {
                start = Some(i);
                placement = Some(lower[i].clone());
            }
            "monitor" | "display" => {
                if i > 0 {
                    match lower[i - 1].as_str() {
                        "next" | "other" => {
                            start = Some(i - 1);
                            placement = Some("next-monitor".into());
                        }
                        "previous" | "prev" | "last" => {
                            start = Some(i - 1);
                            placement = Some("prev-monitor".into());
                        }
                        "second" => {
                            start = Some(i - 1);
                            placement = Some("monitor:2".into());
                        }
                        "first" => {
                            start = Some(i - 1);
                            placement = Some("monitor:1".into());
                        }
                        _ => {}
                    }
                }
                if placement.is_none() {
                    if let Some(n) = lower.get(i + 1).and_then(|w| number_word(w)) {
                        if n >= 1 {
                            start = Some(i);
                            placement = Some(format!("monitor:{n}"));
                        }
                    }
                }
            }
            _ => {}
        }
        if placement.is_some() {
            break 'outer;
        }
    }
    let start = start?;
    let placement = placement?;
    let mut target_words = &words[..start];
    while let Some(last) = target_words.last() {
        let l = last.to_lowercase();
        if matches!(
            l.as_str(),
            "to" | "on" | "onto" | "into" | "in" | "at" | "the" | "a"
        ) {
            target_words = &target_words[..target_words.len() - 1];
        } else {
            break;
        }
    }
    let mut target = target_words.join(" ");
    loop {
        let t = target.trim();
        if t.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("the ")) {
            target = t[4..].trim().to_owned();
        } else {
            break;
        }
    }
    let target = match normalized(&target).as_str() {
        "" | "window" | "this window" | "active window" | "current window" | "it"
        | "application" | "app" => None,
        _ => Some(target),
    };
    Some((target, placement))
}
fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    s.get(..prefix.len())
        .filter(|p| p.eq_ignore_ascii_case(prefix))
        .map(|_| s[prefix.len()..].trim_start())
}

fn is_known_profile_field(canonical: &str) -> bool {
    crate::profile::FIELDS
        .iter()
        .any(|(name, _)| *name == canonical)
}

/// Detects positional requests for the first/top video or result on the page
/// that is already open ("play the first video", "watch the top result") so
/// they click that entry instead of searching for a new video.
fn first_video_request(request: &str) -> Option<String> {
    let cleaned = clean_command(request);
    let n = normalized(&cleaned);
    let mut rest = n.as_str();
    let mut verb = false;
    for prefix in ["play ", "put on ", "watch ", "start playing "] {
        if let Some(stripped) = rest.strip_prefix(prefix) {
            rest = stripped.trim_start();
            verb = true;
            break;
        }
    }
    if !verb {
        return None;
    }
    rest = rest.strip_prefix("the ").unwrap_or(rest).trim();
    loop {
        let before = rest.len();
        for suffix in [
            " please",
            " for me",
            " right now",
            " now",
            " on youtube",
            " on youtube com",
            " on the page",
            " on this page",
            " on the screen",
            " on my screen",
            " in the results",
            " from the results",
            " on the results",
            " on the results page",
            " on the home page",
            " on my home page",
            " on the home feed",
        ] {
            if let Some(stripped) = rest.strip_suffix(suffix) {
                rest = stripped.trim();
            }
        }
        if rest.len() == before {
            break;
        }
    }
    matches!(
        rest,
        "first video"
            | "top video"
            | "first result"
            | "top result"
            | "first one"
            | "video one"
            | "number one video"
            | "first video result"
            | "first video link"
    )
    .then(|| "first video".to_owned())
}

/// Extracts the song or artist from "play …". Returns None for generic requests
/// such as "play music", "play some music" or "play" (those stay media play/pause).
fn play_query(request: &str) -> Option<String> {
    let cleaned = clean_command(request);
    let text = cleaned.trim().trim_end_matches(['.', ',', '?', '!']).trim();
    if !text
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("play "))
    {
        return None;
    }
    let mut rest = text[5..].trim();
    loop {
        let lower = rest.to_lowercase();
        let mut changed = false;
        for suffix in [
            " please",
            " for me",
            " right now",
            " now",
            " on youtube music",
            " on youtube",
            " on spotify",
            " on apple music",
        ] {
            if lower.ends_with(suffix) {
                rest = rest[..rest.len() - suffix.len()].trim();
                changed = true;
                break;
            }
        }
        if !changed {
            break;
        }
    }
    rest = rest.trim_end_matches(['.', ',', '?', '!']).trim();
    let lower = rest.to_lowercase();
    let generic = [
        "",
        "music",
        "some music",
        "my music",
        "the music",
        "songs",
        "some songs",
        "my songs",
        "the songs",
        "tunes",
        "some tunes",
        "the song",
        "the track",
        "a song",
        "it",
        "that",
        "this song",
        "this track",
        "this video",
        "that song",
        "that track",
        "first video",
        "the first video",
        "top video",
        "the top video",
        "first result",
        "the first result",
        "top result",
        "the top result",
        "first one",
        "the first one",
        "video one",
        "number one video",
        "next",
        "next song",
        "next track",
        "next video",
        "next one",
        "the next song",
        "previous",
        "prev",
        "previous song",
        "previous track",
        "previous video",
        "previous one",
        "the previous song",
        "something",
        "anything",
    ];
    if generic.contains(&lower.as_str()) {
        return None;
    }
    loop {
        let lower = rest.to_lowercase();
        let mut stripped = false;
        for prefix in [
            "me ",
            "some ",
            "the song ",
            "song ",
            "the track ",
            "track ",
            "the music ",
            "the ",
        ] {
            if lower.starts_with(prefix) {
                rest = rest[prefix.len()..].trim_start();
                stripped = true;
                break;
            }
        }
        if !stripped {
            break;
        }
    }
    let lower = rest.to_lowercase();
    for prefix in [
        "songs by ",
        "song by ",
        "music by ",
        "tracks by ",
        "track by ",
        "artist ",
        "album ",
        "playlist ",
    ] {
        if lower.starts_with(prefix) {
            rest = rest[prefix.len()..].trim();
            break;
        }
    }
    let rest = rest.trim_end_matches(['.', ',', '?', '!']).trim();
    let lower = rest.to_lowercase();
    if rest.is_empty()
        || matches!(
            lower.as_str(),
            "music" | "some music" | "my music" | "songs" | "some songs" | "the music"
        )
        || rest.chars().count() > 200
        || rest.contains(['\n', '\r'])
    {
        return None;
    }
    Some(rest.to_owned())
}

/// Parses personal profile changes such as "remember my email is a@b.com",
/// "set my phone to 555", "my email is …" or "forget my email". Returns the
/// canonical field and the new value (None forgets the field).
fn parse_profile_update(request: &str) -> Option<(String, Option<String>)> {
    let cleaned = clean_command(request);
    let text = cleaned.trim().trim_end_matches(['.', '?', '!']).trim();
    for verb in ["forget ", "remove ", "delete ", "clear "] {
        if let Some(mut rest) = strip_prefix_ci(text, verb) {
            rest = strip_prefix_ci(rest, "the ").unwrap_or(rest);
            let had_my = strip_prefix_ci(rest, "my ").is_some();
            rest = strip_prefix_ci(rest, "my ").unwrap_or(rest);
            // "delete the project" is not a profile change; only forget/mine forms are.
            if verb != "forget " && !had_my {
                continue;
            }
            let lower = rest.to_lowercase();
            if let Some(idx) = lower.find(" from ") {
                rest = rest[..idx].trim();
            }
            let field = crate::profile::canonical_field(rest)?;
            return Some((field, None));
        }
    }
    let mut body: Option<&str> = None;
    for verb in [
        "remember ", "save ", "update ", "set ", "store ", "change ", "add ", "put ",
    ] {
        if let Some(rest) = strip_prefix_ci(text, verb) {
            if strip_prefix_ci(rest, "my ").is_some()
                || strip_prefix_ci(rest, "that my ").is_some()
            {
                body = Some(rest);
                break;
            }
        }
    }
    let standalone = strip_prefix_ci(text, "my ").is_some() && body.is_none();
    let body = match body {
        Some(b) => strip_prefix_ci(b, "that ").unwrap_or(b),
        None if standalone => text,
        None => return None,
    };
    let body = strip_prefix_ci(body, "my ").unwrap_or(body);
    let lower = body.to_lowercase();
    let mut best: Option<(usize, usize)> = None;
    for (token, right_len) in [(" is ", 4usize), (" as ", 4), (" to ", 4), (": ", 2), (" = ", 3)] {
        if let Some(idx) = lower.find(token) {
            if best.is_none_or(|(b, _)| idx < b) {
                best = Some((idx, right_len));
            }
        }
    }
    let (idx, right_len) = best?;
    let field = crate::profile::canonical_field(body[..idx].trim())?;
    if standalone && !is_known_profile_field(&field) {
        return None;
    }
    let value = body[idx + right_len..].trim();
    let value = value
        .trim_matches(|c: char| matches!(c, '"' | '\'' | ' '))
        .trim();
    let value = value.trim_end_matches([',', ';']).trim();
    if value.is_empty() {
        return None;
    }
    Some((field, Some(value.to_owned())))
}

// Preserve explicit user wording when the small model omits or truncates a call.
fn literal_proposal(kind: &str, request: &str) -> Option<Proposal> {
    let cleaned = clean_command(request);
    let text = cleaned.as_str();
    let after = |prefix: &str| -> Option<&str> {
        text.get(..prefix.len())
            .filter(|p| p.eq_ignore_ascii_case(prefix))?;
        let value = text.get(prefix.len()..)?.trim();
        (!value.is_empty() && value.chars().count() <= 2000).then_some(value)
    };
    match kind {
        "scroll_screen" => {
            let n = normalized(text);
            if n.contains("down") || n.contains("bottom") || n.contains("lower") {
                Some(Proposal::Scroll(true))
            } else if n.contains("up") || n.contains("top") || n.contains("higher") {
                Some(Proposal::Scroll(false))
            } else {
                None
            }
        }
        "close_application" => {
            let name = [
                "close down ",
                "shut down ",
                "close ",
                "quit ",
                "exit ",
                "shut ",
                "terminate ",
                "kill ",
            ]
            .iter()
            .find_map(|p| after(p))?;
            let name = if name
                .get(..4)
                .is_some_and(|p| p.eq_ignore_ascii_case("the "))
            {
                &name[4..]
            } else {
                name
            };
            let mut name = name.trim_end_matches(['.', ',', '?', '!']).trim();
            loop {
                let lower = name.to_ascii_lowercase();
                match [" window", " windows", " app", " application", " program"]
                    .iter()
                    .find(|s| lower.ends_with(*s) && name.len() > s.len())
                {
                    Some(s) => name = name[..name.len() - s.len()].trim_end(),
                    None => break,
                }
            }
            match normalized(name).as_str() {
                "" | "it" | "anything" | "something" | "that" | "app" | "application" | "window"
                | "this" | "current" | "active" => None,
                _ if name.contains([',', ';', '\n']) => None,
                _ => Some(Proposal::Close(name.to_owned())),
            }
        }
        "resize_window" => {
            let normalize_target = |raw: &str| -> Option<String> {
                let t = raw.trim().trim_end_matches(['.', ',', '?', '!']).trim();
                let t = if t.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("the ")) {
                    t[4..].trim()
                } else {
                    t
                };
                match normalized(t).as_str() {
                    "" | "window" | "this window" | "active window" | "current window" | "it" => {
                        None
                    }
                    _ => Some(t.to_owned()),
                }
            };
            for verb in ["make ", "set "] {
                if let Some(rest) = after(verb) {
                    for suffix in [" full screen", " fullscreen"] {
                        let head = rest
                            .len()
                            .checked_sub(suffix.len())
                            .and_then(|cut| rest.get(..cut))
                            .filter(|_| {
                                rest.get(rest.len().saturating_sub(suffix.len())..)
                                    .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
                            });
                        if let Some(head) = head {
                            return Some(Proposal::Resize {
                                target: normalize_target(head),
                                action: "maximize".into(),
                            });
                        }
                    }
                }
            }
            for verb in ["snap ", "move ", "put ", "send "] {
                if let Some(rest) = after(verb) {
                    if let Some((target, placement)) = parse_placement(rest) {
                        return Some(Proposal::Resize { target, action: placement });
                    }
                }
            }
            for (verb, action) in [
                ("maximize ", "maximize"),
                ("minimize ", "minimize"),
                ("restore ", "restore"),
            ] {
                if let Some(rest) = after(verb) {
                    return Some(Proposal::Resize {
                        target: normalize_target(rest),
                        action: action.into(),
                    });
                }
            }
            let rest = after("resize ")?;
            let lower = rest.to_lowercase();
            let (raw_target, raw_dims) = lower
                .rfind(" to ")
                .map(|idx| (&rest[..idx], rest[idx + 4..].trim()))?;
            let dims = raw_dims
                .trim_end_matches(['.', ',', '?', '!'])
                .to_lowercase()
                .replace(" by ", "x")
                .replace('×', "x");
            let nums: Vec<&str> = dims
                .split('x')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            if nums.len() != 2 {
                return None;
            }
            let w: u32 = nums[0].parse().ok()?;
            let h: u32 = nums[1].parse().ok()?;
            if !(200..=7680).contains(&w) || !(150..=4320).contains(&h) {
                return None;
            }
            Some(Proposal::Resize {
                target: normalize_target(raw_target),
                action: format!("{w}x{h}"),
            })
        }
        "press_key" => {
            crate::system::parse_key_speech(request).map(Proposal::PressKey)
        }
        "click_element" => {
            if let Some(target) = first_video_request(request) {
                return Some(Proposal::Click(target));
            }
            let name = [
                "click on ", "click ", "press ", "tap ", "select ", "choose ", "pick ",
            ]
            .iter()
            .find_map(|p| after(p))?;
            let name = if name
                .get(..4)
                .is_some_and(|p| p.eq_ignore_ascii_case("the "))
            {
                name[4..].trim()
            } else {
                name
            };
            let name = name
                .trim_end_matches(['.', ',', '?', '!'])
                .trim();
            let strip_suffix = |name: &str, suffix: &str| -> Option<String> {
                let start = name.len().checked_sub(suffix.len())?;
                (start > 0
                    && name.is_char_boundary(start)
                    && name[start..].eq_ignore_ascii_case(suffix))
                .then(|| name[..start].trim().to_owned())
            };
            let name = [" button", " option", " options", " choice", " choices"]
                .iter()
                .find_map(|suffix| strip_suffix(name, suffix))
                .unwrap_or_else(|| name.to_owned());
            let name = name.trim();
            (!name.is_empty() && !name.contains([',', ';', '\n']))
                .then(|| Proposal::Click(name.to_owned()))
        }
        "type_text" => {
            let clean_box = |raw: &str| -> Option<String> {
                let b = raw
                    .trim()
                    .trim_matches(|c: char| matches!(c, ',' | '.' | ':' | ' '))
                    .trim();
                let b = if b.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("the ")) {
                    b[4..].trim()
                } else {
                    b
                };
                (!b.is_empty()).then(|| b.to_owned())
            };
            let clean_text = |raw: &str| -> Option<String> {
                let t = raw
                    .trim()
                    .trim_matches(|c: char| matches!(c, '"' | '\'' | ' '))
                    .trim();
                (!t.is_empty()).then(|| t.to_owned())
            };
            // Pattern 1: "in [the] <box>, type|write <text>"
            if let Some(rest) = after("in ") {
                let lower = rest.to_lowercase();
                for sep in [
                    ", type ", " type ", ", write ", " write ", ", enter ", " enter ",
                ] {
                    if let Some(idx) = lower.find(sep) {
                        let target = clean_box(&rest[..idx]);
                        let body = clean_text(&rest[idx + sep.len()..])?;
                        return Some(Proposal::TypeText { target, text: body });
                    }
                }
            }
            // Pattern 2: "type|write <text> into|in [the] <box>" or "type <text>"
            let rest = ["type ", "write ", "enter ", "put "]
                .iter()
                .find_map(|p| after(p))?;
            let lower = rest.to_lowercase();
            for sep in [" into ", " in "] {
                if let Some(idx) = lower.rfind(sep) {
                    let body = clean_text(&rest[..idx])?;
                    let target = clean_box(&rest[idx + sep.len()..]);
                    return Some(Proposal::TypeText { target, text: body });
                }
            }
            Some(Proposal::TypeText {
                target: None,
                text: clean_text(rest)?,
            })
        }
        "open_project" => Some(Proposal::Project),
        "open_folder" => {
            let path = [
                "show me the folder ",
                "show me folder ",
                "show me the directory ",
                "show me directory ",
                "browse the folder ",
                "browse folder ",
                "browse the directory ",
                "browse directory ",
                "open the folder ",
                "open folder ",
                "open the directory ",
                "open directory ",
                "show the folder ",
                "show folder ",
                "show the directory ",
                "show directory ",
                "reveal the folder ",
                "reveal folder ",
                "reveal the directory ",
                "reveal directory ",
            ]
            .iter()
            .find_map(|p| after(p))?;
            (!path.is_empty() && !mentioned(path, "and") && !mentioned(path, "or"))
                .then(|| Proposal::Folder(path.to_owned()))
        }
        "open_website" => {
            let url = [
                "navigate to ",
                "take me to ",
                "browse to ",
                "go to ",
                "visit ",
                "pull up ",
                "open ",
            ]
            .iter()
            .find_map(|p| after(p))?;
            let spoken_dots = url.split_whitespace().any(|w| w.eq_ignore_ascii_case("dot"));
            let url = if spoken_dots {
                url.split_whitespace()
                    .map(|w| if w.eq_ignore_ascii_case("dot") { "." } else { w })
                    .collect::<String>()
            } else {
                url.to_owned()
            };
            let url = url.trim_end_matches(['.', ',', '?', '!']);
            if url.is_empty() || url.contains(' ') {
                return None;
            }
            let lower = url.to_ascii_lowercase();
            let resolved = if !url.contains('.')
                && !lower.contains("://")
                && !matches!(lower.as_str(), "localhost" | "intranet" | "router")
            {
                format!("{url}.com")
            } else {
                url.to_owned()
            };
            Some(Proposal::Website(resolved))
        }
        "open_settings" => {
            let page = crate::actions::SETTINGS_PAGES
                .iter()
                .filter(|(name, _)| mentioned(request, name))
                .max_by_key(|(name, _)| name.len());
            Some(match page {
                Some((name, _)) => Proposal::SettingsPage((*name).to_owned()),
                None => Proposal::Settings,
            })
        }
        "read_screen" => Some(Proposal::Screen),
        "open_application" => {
            let name = [
                "bring up ",
                "fire up ",
                "pull up ",
                "boot up ",
                "show me ",
                "launch ",
                "start ",
                "run ",
                "open up ",
                "open ",
                "show ",
                "load ",
            ]
            .iter()
            .find_map(|p| after(p))?;
            let name = if name
                .get(..5)
                .is_some_and(|p| p.eq_ignore_ascii_case("like "))
            {
                name[5..].trim_start()
            } else {
                name
            };
            let name = if name
                .get(..3)
                .is_some_and(|p| p.eq_ignore_ascii_case("me "))
            {
                name[3..].trim_start()
            } else {
                name
            };
            let name = if name
                .get(..4)
                .is_some_and(|p| p.eq_ignore_ascii_case("the "))
            {
                &name[4..]
            } else {
                name
            };
            let name = name.trim_end_matches(['.', ',', '?', '!']).trim();
            let name = if name.len() > 7
                && name[name.len() - 7..].eq_ignore_ascii_case(" please")
            {
                name[..name.len() - 7]
                    .trim_end_matches(['.', ',', '?', '!'])
                    .trim()
            } else {
                name
            };
            if name.contains([',', ';', '\n']) || mentioned(name, "and") || mentioned(name, "or") {
                return None;
            }
            match normalized(name).as_str() {
                "" | "it" | "anything" | "something" | "that" | "an app" => None,
                "calculator" | "windows calculator" => Some(Proposal::Calculator),
                "notepad" | "windows notepad" => Some(Proposal::Notepad),
                _ => Some(Proposal::Application(name.to_owned())),
            }
        }
        "focus_window" => {
            let raw = [
                "switch over to ",
                "go back to ",
                "return to ",
                "jump to ",
                "change to ",
                "switch to ",
                "focus on ",
                "focus ",
                "activate ",
                "bring ",
            ]
            .iter()
            .find_map(|p| after(p))?;
            let mut name = raw.trim_end_matches(['.', ',', '?', '!']).trim();
            for suffix in [" to the front", " to front", " up"] {
                let cut = name.len().saturating_sub(suffix.len());
                if name.len() > suffix.len()
                    && name.is_char_boundary(cut)
                    && name[cut..].eq_ignore_ascii_case(suffix)
                {
                    name = name[..cut].trim();
                }
            }
            let mut name = if name.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("the ")) {
                name[4..].trim()
            } else {
                name
            };
            name = name.trim_end_matches(['.', ',', '?', '!']).trim();
            if name.is_empty()
                || name.contains([',', ';', '\n'])
                || mentioned(name, "and")
                || mentioned(name, "or")
                || matches!(normalized(name).as_str(), "it" | "that" | "window")
            {
                return None;
            }
            Some(Proposal::Focus(name.to_owned()))
        }
        "undo_action" => Some(Proposal::Undo),
        "reopen_application" => {
            let clean_name = |raw: &str| -> Option<String> {
                let name = raw.trim_end_matches(['.', ',', '?', '!']).trim();
                let name = if name.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("the ")) {
                    name[4..].trim()
                } else {
                    name
                };
                match normalized(name).as_str() {
                    "" | "it" | "that" | "last app" => None,
                    _ if name.contains([',', ';', '\n']) || mentioned(name, "and") => None,
                    _ => Some(name.to_owned()),
                }
            };
            if let Some(name) = ["reopen ", "re-open ", "restart ", "open again "]
                .iter()
                .find_map(|p| after(p))
            {
                return match normalized(name).as_str() {
                    "" | "it" | "that" | "last app" => Some(Proposal::Undo),
                    _ => clean_name(name).map(Proposal::Reopen),
                };
            }
            if let Some(rest) = after("open ") {
                let trimmed = rest.trim_end_matches(['.', ',', '?', '!']).trim();
                if trimmed.len() > 6
                    && trimmed
                        .get(trimmed.len() - 6..)
                        .is_some_and(|s| s.eq_ignore_ascii_case(" again"))
                {
                    let name = trimmed[..trimmed.len() - 6].trim();
                    if let Some(found) = clean_name(name) {
                        return Some(Proposal::Reopen(found));
                    }
                }
            }
            Some(Proposal::Undo)
        }
        "volume_control" => {
            let n = normalized(text);
            let action = if n.contains("mute") {
                "mute"
            } else if ["up", "increase", "raise", "louder", "higher", "boost"]
                .iter()
                .any(|w| mentioned(&n, w))
            {
                "up"
            } else if ["down", "decrease", "lower", "quieter", "softer", "reduce"]
                .iter()
                .any(|w| mentioned(&n, w))
            {
                "down"
            } else {
                return None;
            };
            Some(Proposal::Volume(action.into()))
        }
        "media_control" => {
            let n = normalized(text);
            let action = if n.contains("stop") {
                "stop"
            } else if n.contains("next") || n.contains("skip") || n.contains("forward") {
                "next"
            } else if n.contains("previous")
                || n.contains("prev")
                || n.contains("go back")
                || n.contains("rewind")
            {
                "previous"
            } else if n.contains("pause") || n.contains("play") || n.contains("resume") {
                "play_pause"
            } else {
                return None;
            };
            Some(Proposal::Media(action.into()))
        }
        "lock_pc" => Some(Proposal::Lock),
        "copy_clipboard" => Some(Proposal::Copy),
        "paste_clipboard" => Some(Proposal::Paste),
        "remind_me" => {
            let (seconds, text) = parse_reminder(request)?;
            Some(Proposal::Remind { seconds, text })
        }
        "run_routine" => {
            let name = ["run routine ", "start routine ", "play routine "]
                .iter()
                .find_map(|p| after(p))?;
            let name = name.trim_end_matches(['.', ',', '?', '!']).trim();
            (!name.is_empty() && !name.contains([',', ';', '\n']) && name.chars().count() <= 60)
                .then(|| Proposal::RunRoutine(name.to_owned()))
        }
        "play_music" => play_query(request).map(Proposal::PlayMusic),
        "fill_form" => {
            let overwrite = normalized(text)
                .split_whitespace()
                .any(|w| matches!(w, "overwrite" | "replace" | "refill"));
            Some(Proposal::FillForm { overwrite })
        }
        "update_profile" => parse_profile_update(request).map(|(field, value)| {
            Proposal::ProfileUpdate { field, value }
        }),
        "remember_fact" => {
            let fact = [
                "remember ",
                "note that ",
                "note this ",
                "make a note ",
                "keep in mind ",
                "save this ",
                "don't forget ",
                "don t forget ",
                "dont forget ",
                "do not forget ",
                "never forget ",
            ]
            .iter()
            .find_map(|p| after(p))?;
            let fact = if fact
                .get(..5)
                .is_some_and(|p| p.eq_ignore_ascii_case("that "))
            {
                &fact[5..]
            } else {
                fact
            };
            (!fact.is_empty()).then(|| Proposal::Remember(fact.to_owned()))
        }
        _ => None,
    }
}
fn parse_proposal(result: &Value, request: &str) -> Option<Proposal> {
    if ["do not", "don t", "never", "cancel", "not open"]
        .iter()
        .any(|phrase| mentioned(request, phrase))
    {
        return None;
    }
    let calls = result.get("function_calls")?.as_array()?;
    if calls.len() != 1 {
        return None;
    }
    let call = &calls[0];
    let args = call.get("arguments")?.as_object()?;
    let arg = |key: &str| -> Option<String> {
        let s = args.get(key)?.as_str()?.trim();
        if args.len() != 1 || s.is_empty() || s.chars().count() > 2000 || !mentioned(request, s) {
            return None;
        }
        Some(s.to_owned())
    };
    match call.get("name")?.as_str()? {
        "open_application" => {
            let name = arg("application")?;
            match normalized(&name).as_str() {
                "it" | "anything" | "something" | "that" | "an app" => None,
                "calculator" | "windows calculator" => Some(Proposal::Calculator),
                "notepad" | "windows notepad" => Some(Proposal::Notepad),
                _ => Some(Proposal::Application(name)),
            }
        }
        "open_project"
            if args.is_empty()
                && (mentioned(request, "project") || mentioned(request, "workspace")) =>
        {
            Some(Proposal::Project)
        }
        "open_folder" => Some(Proposal::Folder(arg("path")?)),
        "open_file" => Some(Proposal::File(arg("path")?)),
        "open_website" => Some(Proposal::Website(arg("url")?)),
        "open_settings" if args.is_empty() && mentioned(request, "settings") => {
            Some(Proposal::Settings)
        }
        "search_project" => Some(Proposal::Search(arg("query")?)),
        "read_screen" if args.is_empty() && mentioned(request, "screen") => Some(Proposal::Screen),
        "press_key" => crate::system::parse_key_speech(request).map(Proposal::PressKey),
        "remember_fact" => {
            let fact = args.get("fact")?.as_str()?.trim();
            if args.len() == 1 && !fact.is_empty() && fact.chars().count() <= 2000 {
                Some(Proposal::Remember(fact.to_owned()))
            } else {
                None
            }
        }
        "play_music" => Some(Proposal::PlayMusic(arg("query")?)),
        "fill_form" if args.keys().all(|k| k == "overwrite") => {
            let overwrite = args
                .get("overwrite")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            (mentioned(request, "form")
                || mentioned(request, "details")
                || mentioned(request, "fields"))
                .then_some(Proposal::FillForm { overwrite })
        }
        "update_profile" => {
            let field = args.get("field")?.as_str()?.trim();
            let canonical = crate::profile::canonical_field(field)?;
            if !mentioned(request, field) {
                return None;
            }
            let value = match args.get("value") {
                Some(Value::String(v)) => {
                    let v = v.trim();
                    if v.is_empty() || v.chars().count() > 300 || !mentioned(request, v) {
                        return None;
                    }
                    Some(v.to_owned())
                }
                Some(Value::Null) | None => None,
                _ => return None,
            };
            Some(Proposal::ProfileUpdate { field: canonical, value })
        }
        _ => None,
    }
}
/// Lowest model confidence accepted from the full-catalog fallback. Static or
/// gibberish requests stay well below this; real commands measured 0.21-0.57.
const FALLBACK_CONFIDENCE: f64 = 0.18;

fn parse_full_catalog(result: &Value, request: &str) -> Option<Proposal> {
    if ["do not", "don t", "never", "cancel", "not open"]
        .iter()
        .any(|phrase| mentioned(request, phrase))
    {
        return None;
    }
    if (mentioned(request, "shut down") || mentioned(request, "shutdown"))
        && ["computer", "pc", "system", "windows", "laptop", "machine"]
            .iter()
            .any(|w| mentioned(request, w))
    {
        return None;
    }
    if result
        .pointer("/validation/negation")
        .and_then(Value::as_bool)
        == Some(true)
    {
        return None;
    }
    let confidence = result.get("confidence").and_then(Value::as_f64)?;
    if confidence < FALLBACK_CONFIDENCE {
        return None;
    }
    let calls = result.get("function_calls")?.as_array()?;
    if calls.len() != 1 {
        return None;
    }
    let call = &calls[0];
    let name = call.get("name")?.as_str()?;
    let args = call.get("arguments")?.as_object()?;
    let one = |key: &str| -> Option<String> {
        let s = args.get(key)?.as_str()?.trim();
        if args.len() != 1 || s.is_empty() || s.chars().count() > 2000 || !mentioned(request, s) {
            return None;
        }
        Some(s.to_owned())
    };
    let clean_name = |raw: &str| -> Option<String> {
        let mut name = raw.trim().trim_end_matches(['.', ',', '?', '!']).trim();
        if name.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("the ")) {
            name = name[4..].trim();
        }
        if name.is_empty()
            || name.chars().count() > 200
            || name.contains([',', ';', '\n'])
            || matches!(
                normalized(name).as_str(),
                "it" | "that" | "this" | "window" | "app" | "application" | "something"
                    | "anything"
            )
        {
            return None;
        }
        Some(name.to_owned())
    };
    match name {
        "scroll_screen" => {
            if args.len() != 1 {
                return None;
            }
            match args.get("direction")?.as_str()? {
                "down" => Some(Proposal::Scroll(true)),
                "up" => Some(Proposal::Scroll(false)),
                _ => None,
            }
        }
        "close_application" => {
            let name = clean_name(&one("application")?)?;
            if matches!(
                normalized(&name).as_str(),
                "computer" | "pc" | "system" | "windows" | "laptop" | "machine"
            ) {
                return None;
            }
            Some(Proposal::Close(name))
        }
        "focus_window" => Some(Proposal::Focus(clean_name(&one("application")?)?)),
        "reopen_application" => Some(Proposal::Reopen(clean_name(&one("application")?)?)),
        "run_routine" => {
            let name = clean_name(&one("name")?)?;
            if name.chars().count() > 60 || mentioned(&name, "and") {
                return None;
            }
            Some(Proposal::RunRoutine(name))
        }
        "click_element" => {
            let raw = clean_name(&one("name")?)?;
            let mut candidate = raw.as_str();
            for suffix in [" button", " options", " option", " choices", " choice"] {
                if candidate.len() > suffix.len()
                    && candidate
                        .is_char_boundary(candidate.len() - suffix.len())
                    && candidate[candidate.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
                {
                    candidate = candidate[..candidate.len() - suffix.len()].trim();
                    break;
                }
            }
            (!candidate.is_empty()).then(|| Proposal::Click(candidate.to_owned()))
        }
        "resize_window" => {
            if !args.keys().all(|k| k == "action" || k == "target") {
                return None;
            }
            let action = args.get("action")?.as_str()?.trim().to_lowercase();
            let valid_action = matches!(
                action.as_str(),
                "maximize"
                    | "minimize"
                    | "restore"
                    | "left"
                    | "right"
                    | "next-monitor"
                    | "prev-monitor"
            ) || action
                .strip_prefix("monitor:")
                .is_some_and(|n| n.parse::<u32>().is_ok_and(|n| (1..=16).contains(&n)))
                || action.split_once('x').is_some_and(|(w, h)| {
                    w.parse::<u32>().is_ok_and(|w| (200..=7680).contains(&w))
                        && h.parse::<u32>().is_ok_and(|h| (150..=4320).contains(&h))
                });
            if !valid_action {
                return None;
            }
            let target = match args.get("target") {
                Some(Value::Null) | None => None,
                Some(Value::String(t)) => {
                    let t = t.trim();
                    let t = if t.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("the ")) {
                        t[4..].trim()
                    } else {
                        t
                    };
                    if t.is_empty() || t.chars().count() > 200 || !mentioned(request, t) {
                        return None;
                    }
                    match normalized(t).as_str() {
                        "it" | "this" | "that" | "window" | "this window" | "active window"
                        | "current window" => None,
                        _ => Some(t.to_owned()),
                    }
                }
                _ => return None,
            };
            Some(Proposal::Resize { target, action })
        }
        "press_key" => {
            if let Some(key) = crate::system::parse_key_speech(request) {
                return Some(Proposal::PressKey(key));
            }
            let keys = args.get("keys")?.as_str()?.trim();
            if args.len() != 1 || keys.is_empty() || keys.chars().count() > 80 {
                return None;
            }
            crate::system::parse_key_speech(&format!("press {keys}")).map(Proposal::PressKey)
        }
        "type_text" => {
            if !args.keys().all(|k| k == "text" || k == "target") {
                return None;
            }
            let text = args.get("text")?.as_str()?.trim();
            if text.is_empty() || text.chars().count() > 2000 || !mentioned(request, text) {
                return None;
            }
            let target = match args.get("target") {
                Some(Value::Null) | None => None,
                Some(Value::String(t)) => {
                    let t = t.trim();
                    if t.is_empty() || t.chars().count() > 200 || !mentioned(request, t) {
                        return None;
                    }
                    let t = if t.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("the ")) {
                        t[4..].trim()
                    } else {
                        t
                    };
                    (!t.is_empty()).then(|| t.to_owned())
                }
                _ => return None,
            };
            Some(Proposal::TypeText {
                target,
                text: text.to_owned(),
            })
        }
        "volume_control" => {
            if args.len() != 1 {
                return None;
            }
            match args.get("action")?.as_str()? {
                action @ ("up" | "down" | "mute") => Some(Proposal::Volume(action.into())),
                _ => None,
            }
        }
        "media_control" => {
            if args.len() != 1 {
                return None;
            }
            match args.get("action")?.as_str()? {
                action @ ("play_pause" | "next" | "previous" | "stop") => {
                    Some(Proposal::Media(action.into()))
                }
                _ => None,
            }
        }
        "lock_pc" => {
            if !args.is_empty() || !mentioned(request, "lock") {
                return None;
            }
            let ok = [
                "computer",
                "pc",
                "screen",
                "windows",
                "workstation",
                "laptop",
                "it",
            ]
            .iter()
            .any(|w| mentioned(request, w));
            ok.then_some(Proposal::Lock)
        }
        "undo_action" => {
            if !args.is_empty() {
                return None;
            }
            let ok = ["undo", "revert", "back"]
                .iter()
                .any(|w| mentioned(request, w));
            ok.then_some(Proposal::Undo)
        }
        "copy_clipboard" => {
            (args.is_empty() && mentioned(request, "copy")).then_some(Proposal::Copy)
        }
        "paste_clipboard" => {
            (args.is_empty() && mentioned(request, "paste")).then_some(Proposal::Paste)
        }
        "remind_me" => {
            if let Some((seconds, text)) = parse_reminder(request) {
                return Some(Proposal::Remind { seconds, text });
            }
            let minutes = args.get("minutes")?.as_u64()?;
            if !(1..=24 * 60).contains(&minutes) {
                return None;
            }
            let text = args.get("text").and_then(Value::as_str).unwrap_or("").trim();
            if text.chars().count() > 300 {
                return None;
            }
            Some(Proposal::Remind {
                seconds: minutes * 60,
                text: text.to_owned(),
            })
        }
        "play_music" => Some(Proposal::PlayMusic(one("query")?)),
        "open_file" => {
            let lower = request.to_lowercase();
            let ok = mentioned(request, "file")
                || [
                    ".md", ".txt", ".pdf", ".rs", ".docx", ".csv", ".json", ".toml", ".yaml",
                    ".yml", ".png", ".jpg",
                ]
                .iter()
                .any(|ext| lower.contains(ext));
            ok.then(|| parse_proposal(result, request)).flatten()
        }
        "open_folder" => {
            let ok = mentioned(request, "folder")
                || mentioned(request, "directory")
                || mentioned(request, "dir")
                || request.contains('\\')
                || request.contains('/');
            ok.then(|| parse_proposal(result, request)).flatten()
        }
        "search_project" => {
            let ok = [
                "project",
                "workspace",
                "files",
                "file",
                "folder",
                "folders",
                "directory",
                "repo",
            ]
            .iter()
            .any(|w| mentioned(request, w));
            ok.then(|| parse_proposal(result, request)).flatten()
        }
        "open_website" => {
            let lower = request.to_lowercase();
            let ok = mentioned(request, "website")
                || mentioned(request, "site")
                || mentioned(request, "page")
                || lower.contains("https://")
                || lower.contains("http://")
                || [".com", ".org", ".net", ".io", ".dev", ".app"]
                    .iter()
                    .any(|s| lower.contains(s));
            ok.then(|| parse_proposal(result, request)).flatten()
        }
        "remember_fact" => {
            let ok = ["remember", "note", "keep in mind", "save this"]
                .iter()
                .any(|w| mentioned(request, w));
            ok.then(|| parse_proposal(result, request)).flatten()
        }
        "open_application" | "open_project" | "open_settings" | "read_screen" | "fill_form"
        | "update_profile" => parse_proposal(result, request),
        _ => None,
    }
}
fn parse_output(bytes: &[u8]) -> Result<Value, String> {
    let text = String::from_utf8_lossy(bytes);
    text.lines()
        .rev()
        .find_map(|line| serde_json::from_str(line.trim()).ok())
        .ok_or_else(|| {
            format!(
                "Cactus returned no JSON: {}",
                text.chars().take(200).collect::<String>()
            )
        })
}
#[derive(Clone)]
pub struct Cactus {
    pub runner: PathBuf,
    pub speech: PathBuf,
    pub command: PathBuf,
    /// Speech backend: "cactus" (default, Whistle) or "tinyasr".
    pub speech_backend: String,
    pub tinyasr_model: PathBuf,
    pub tinyasr_vad: PathBuf,
}
impl Cactus {
    pub fn probe_needle(&self) -> Result<(), String> {
        self.run(&[
            "--model".as_ref(),
            self.command.as_os_str(),
            "--prompt".as_ref(),
            "Reply with OK".as_ref(),
        ])?;
        Ok(())
    }
    fn run(&self, args: &[&std::ffi::OsStr]) -> Result<Value, String> {
        let output = Command::new(&self.runner)
            .args(args)
            .creation_flags(0x08000000)
            .output()
            .map_err(|e| format!("Could not start Cactus: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "Cactus failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        let result = parse_output(&output.stdout)?;
        if result.get("success").and_then(Value::as_bool) == Some(false) {
            return Err(format!(
                "Cactus: {}",
                result.get("error").unwrap_or(&Value::Null)
            ));
        }
        Ok(result)
    }
    pub fn transcribe(
        &self,
        wav: &Path,
        learned_keywords: &[String],
        language: &str,
    ) -> Result<String, String> {
        if self.speech_backend.trim().eq_ignore_ascii_case("tinyasr") {
            return crate::tinyasr_local::transcribe(
                wav,
                &self.tinyasr_model,
                &self.tinyasr_vad,
                language,
            );
        }
        let keywords = merge_keywords(learned_keywords, crate::actions::speech_keywords()).join("\n");
        let hints = if keywords.is_empty() {
            None
        } else {
            tempfile::Builder::new()
                .suffix(".txt")
                .tempfile()
                .ok()
                .and_then(|mut file| {
                    file.write_all(keywords.as_bytes()).ok()?;
                    Some(file)
                })
        };
        let hinted = hints.as_ref().and_then(|file| {
            self.run(&audio_args(
                self.speech.as_os_str(),
                language,
                Some(file.path().as_os_str()),
                wav.as_os_str(),
            ))
            .ok()
        });
        let v = if let Some(value) = hinted {
            value
        } else {
            self.run(&audio_args(
                self.speech.as_os_str(),
                language,
                None,
                wav.as_os_str(),
            ))?
        };
        Ok(v.get("text")
            .or_else(|| v.get("response"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .into())
    }
    pub fn propose(&self, text: &str, context: &str) -> Result<Option<Proposal>, String> {
        let parts = split_command_chain(text);
        if parts.len() > 1 {
            let mut steps = Vec::with_capacity(parts.len());
            for part in &parts {
                match self.propose_single(part, context)? {
                    Some(p) => steps.push(p),
                    // If a step cannot be resolved, fall back to treating the whole
                    // request as one command (previous behaviour).
                    None => return self.propose_single(text, context),
                }
            }
            return Ok(Some(Proposal::Chain(steps)));
        }
        self.propose_single(text, context)
    }
    fn propose_single(&self, text: &str, context: &str) -> Result<Option<Proposal>, String> {
        let Some(kind) = route(text) else {
            return self.needle_fallback(text, context);
        };
        if matches!(
            kind,
            "scroll_screen"
                | "open_application"
                | "open_settings"
                | "close_application"
                | "resize_window"
                | "click_element"
                | "press_key"
                | "type_text"
                | "focus_window"
                | "read_screen"
                | "remember_fact"
                | "undo_action"
                | "reopen_application"
                | "volume_control"
                | "media_control"
                | "lock_pc"
                | "copy_clipboard"
                | "paste_clipboard"
                | "remind_me"
                | "run_routine"
                | "play_music"
                | "fill_form"
                | "update_profile"
        ) {
            return match literal_proposal(kind, text) {
                Some(proposal) => Ok(Some(proposal)),
                None => self.needle_fallback(text, context),
            };
        }
        let catalog: Value = serde_json::from_str(TOOLS).map_err(|e| e.to_string())?;
        let selected: Vec<&Value> = catalog
            .as_array()
            .ok_or("Invalid tool catalog")?
            .iter()
            .filter(|tool| tool.get("name").and_then(Value::as_str) == Some(kind))
            .collect();
        if selected.len() != 1 {
            return Err(format!("Missing tool: {kind}"));
        }
        let selected = serde_json::to_vec(&selected).map_err(|e| e.to_string())?;
        let mut tools = tempfile::Builder::new()
            .suffix(".json")
            .tempfile()
            .map_err(|e| e.to_string())?;
        tools.write_all(&selected).map_err(|e| e.to_string())?;
        tools.flush().map_err(|e| e.to_string())?;
        let mut system = tempfile::Builder::new()
            .suffix(".txt")
            .tempfile()
            .map_err(|e| e.to_string())?;
        system
            .write_all(context.as_bytes())
            .map_err(|e| e.to_string())?;
        system.flush().map_err(|e| e.to_string())?;
        let result = self.run(&[
            "--model".as_ref(),
            self.command.as_os_str(),
            "--tools".as_ref(),
            tools.path().as_os_str(),
            "--system".as_ref(),
            system.path().as_os_str(),
            "--prompt".as_ref(),
            text.as_ref(),
        ]);
        let literal = literal_proposal(kind, text);
        match result {
            Ok(result) => {
                let proposed = parse_proposal(&result, text).filter(|p| p.kind() == kind);
                match literal.or(proposed) {
                    Some(proposal) => Ok(Some(proposal)),
                    None => self.needle_fallback(text, context),
                }
            }
            Err(_) if literal.is_some() => Ok(literal),
            Err(error) => Err(error),
        }
    }
    fn needle_fallback(&self, text: &str, context: &str) -> Result<Option<Proposal>, String> {
        let mut tools = tempfile::Builder::new()
            .suffix(".json")
            .tempfile()
            .map_err(|e| e.to_string())?;
        tools
            .write_all(TOOLS.as_bytes())
            .map_err(|e| e.to_string())?;
        tools.flush().map_err(|e| e.to_string())?;
        let mut system = tempfile::Builder::new()
            .suffix(".txt")
            .tempfile()
            .map_err(|e| e.to_string())?;
        system
            .write_all(context.as_bytes())
            .map_err(|e| e.to_string())?;
        system.flush().map_err(|e| e.to_string())?;
        let result = self.run(&[
            "--model".as_ref(),
            self.command.as_os_str(),
            "--tools".as_ref(),
            tools.path().as_os_str(),
            "--system".as_ref(),
            system.path().as_os_str(),
            "--prompt".as_ref(),
            text.as_ref(),
        ]);
        Ok(result
            .ok()
            .and_then(|result| parse_full_catalog(&result, text)))
    }
}
pub fn defaults(root: &Path) -> Cactus {
    Cactus {
        runner: root.join("runtime/cactus.exe"),
        speech: root.join("models/whistle.cact"),
        command: root.join("models/needle3.cact"),
        speech_backend: "cactus".into(),
        tinyasr_model: root.join("models/tinyasr").join(crate::tinyasr_local::DEFAULT_PACK),
        tinyasr_vad: root.join("models/tinyasr").join(crate::tinyasr_local::DEFAULT_VAD),
    }
}
/// Builds the Whisper/Whistle CLI arguments, forcing the language when set and
/// optionally attaching a keyword-hints file.
fn audio_args<'a>(
    speech: &'a std::ffi::OsStr,
    language: &'a str,
    keywords: Option<&'a std::ffi::OsStr>,
    wav: &'a std::ffi::OsStr,
) -> Vec<&'a std::ffi::OsStr> {
    let mut args: Vec<&std::ffi::OsStr> = vec!["--model".as_ref(), speech];
    let language = language.trim();
    if !language.is_empty() {
        args.push("--audio-language".as_ref());
        args.push(language.as_ref());
    }
    if let Some(keywords) = keywords {
        args.push("--audio-keywords".as_ref());
        args.push(keywords);
    }
    args.push("--audio".as_ref());
    args.push(wav);
    args
}
/// Combines learned vocabulary with app/window hints for `--audio-keywords`.
/// Learned terms come first, duplicates are removed case-insensitively, and the
/// list is capped at 256 entries.
fn merge_keywords(learned: &[String], base: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut keywords = Vec::new();
    for word in learned.iter().cloned().chain(base) {
        let word = word.trim();
        if word.is_empty() || word.chars().count() > 60 || word.chars().any(char::is_control) {
            continue;
        }
        if seen.insert(word.to_lowercase()) {
            keywords.push(word.to_owned());
        }
        if keywords.len() >= 256 {
            break;
        }
    }
    keywords
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn clicks_first_video_instead_of_searching_for_it() {
        assert_eq!(route("Play the first video"), Some("click_element"));
        assert_eq!(route("play first video on YouTube"), Some("click_element"));
        assert_eq!(route("Watch the top result"), Some("click_element"));
        assert_eq!(route("Put on the first video please"), Some("click_element"));
        assert_eq!(
            literal_proposal("click_element", "Play the first video"),
            Some(Proposal::Click("first video".into()))
        );
        assert_eq!(
            literal_proposal("click_element", "Play the top video on YouTube"),
            Some(Proposal::Click("first video".into()))
        );
        assert_eq!(literal_proposal("play_music", "Play the first video"), None);
        assert_eq!(literal_proposal("play_music", "Play the top result"), None);
        assert_eq!(route("Play Shape of You"), Some("play_music"));
        assert_eq!(
            literal_proposal("play_music", "Play Shape of You"),
            Some(Proposal::PlayMusic("Shape of You".into()))
        );
        let chain = split_command_chain("Go to YouTube and play the first video");
        assert_eq!(chain.len(), 2);
        assert_eq!(chain[1], "play the first video");
        assert_eq!(route(&chain[1]), Some("click_element"));
        assert_eq!(route("Play the first video game"), Some("play_music"));
    }
    #[test]
    fn routes_explicit_requests_without_defaulting_to_calculator() {
        assert_eq!(
            route("Please open the calculator"),
            Some("open_application")
        );
        assert_eq!(route("Open the project folder"), Some("open_project"));
        assert_eq!(route("What is on my screen"), Some("read_screen"));
        assert_eq!(route("Do not open Chrome"), None);
        assert_eq!(route("Close Notepad"), Some("close_application"));
        assert_eq!(route("Do not close Notepad"), None);
        assert!(matches!(
            literal_proposal("close_application", "Close Notepad"),
            Some(Proposal::Close(s)) if s == "Notepad"
        ));
        assert!(matches!(
            literal_proposal("resize_window", "Maximize Chrome"),
            Some(Proposal::Resize { target: Some(t), action }) if t == "Chrome" && action == "maximize"
        ));
        assert!(matches!(
            literal_proposal("resize_window", "Resize Notepad to 800 by 600"),
            Some(Proposal::Resize { target: Some(t), action }) if t == "Notepad" && action == "800x600"
        ));
        assert!(matches!(
            literal_proposal("resize_window", "Resize window to 1280x720"),
            Some(Proposal::Resize { target: None, action }) if action == "1280x720"
        ));
        assert_eq!(route("Scroll down"), Some("scroll_screen"));
        assert_eq!(route("Please scroll up"), Some("scroll_screen"));
        assert_eq!(route("Do not scroll down"), None);
        assert!(matches!(
            literal_proposal("scroll_screen", "Scroll down"),
            Some(Proposal::Scroll(true))
        ));
        assert_eq!(Proposal::Scroll(true).argument(), Some("down"));
        assert_eq!(Proposal::Scroll(false).argument(), Some("up"));
        assert_eq!(route("Run Notepad"), Some("open_application"));
        assert_eq!(route("Fire up Paint"), Some("open_application"));
        assert_eq!(route("Reveal the project directory"), Some("open_project"));
        assert_eq!(route("Browse folder D:\\Projects"), Some("open_folder"));
        assert_eq!(route("View file Cargo.toml"), Some("open_file"));
        assert_eq!(route("Navigate to docs.rs"), Some("open_website"));
        assert_eq!(route("Locate main.rs in the workspace"), Some("search_project"));
        assert_eq!(route("Scan my screen"), Some("read_screen"));
        assert_eq!(route("Note that we use egui"), Some("remember_fact"));
        assert_eq!(route("Keep in mind that tests run offline"), Some("remember_fact"));
        assert_eq!(
            clean_command("Um, can you uh open like Calculator?"),
            "open like Calculator?"
        );
        assert_eq!(route("Um, can you uh open Calculator"), Some("open_application"));
        assert!(matches!(
            literal_proposal("open_application", "Um, uh, open like Notepad, please."),
            Some(Proposal::Notepad)
        ));
        assert_eq!(route("Okay so um scroll down"), Some("scroll_screen"));
        assert_eq!(route("Click the Send button"), Some("click_element"));
        assert_eq!(route("Don't click Send"), None);
        assert!(matches!(
            literal_proposal("click_element", "Click the Send button"),
            Some(Proposal::Click(s)) if s == "Send"
        ));
        assert_eq!(route("Click enter"), Some("press_key"));
        assert_eq!(route("Click A"), Some("press_key"));
        assert_eq!(route("Click C"), Some("press_key"));
        // "click on C" / "click the C option" is a visible option, not the C key.
        assert_eq!(route("Click on C"), Some("click_element"));
        assert_eq!(route("Click the C option"), Some("click_element"));
        assert_eq!(route("Click on A"), Some("click_element"));
        assert_eq!(route("Click on the C key"), Some("press_key"));
        assert_eq!(route("Click the option C"), Some("click_element"));
        assert!(matches!(
            literal_proposal("click_element", "Click on C"),
            Some(Proposal::Click(s)) if s == "C"
        ));
        assert_eq!(route("Press ctrl shift plus t"), Some("press_key"));
        assert_eq!(route("Press ctrl+shift+t"), Some("press_key"));
        assert_eq!(route("Press the Escape key"), Some("press_key"));
        assert_eq!(route("Click the YouTube Brazilian button"), Some("click_element"));
        assert_eq!(route("Click on the red button"), Some("click_element"));
        assert!(matches!(
            literal_proposal("press_key", "Click enter"),
            Some(Proposal::PressKey(k)) if k == "enter"
        ));
        assert!(matches!(
            literal_proposal("press_key", "Click A"),
            Some(Proposal::PressKey(k)) if k == "a"
        ));
        assert!(matches!(
            literal_proposal("press_key", "Click ctrl shift plus t"),
            Some(Proposal::PressKey(k)) if k == "ctrl+shift+t"
        ));
        assert_eq!(
            Proposal::PressKey("ctrl+shift+t".into()).label(),
            "Press Ctrl+Shift+T"
        );
        assert_eq!(
            Proposal::PressKey("enter".into()).kind(),
            "press_key"
        );
        assert_eq!(
            Proposal::PressKey("ctrl+shift+t".into()).argument(),
            Some("ctrl+shift+t")
        );
        assert!(matches!(
            literal_proposal("type_text", "In the reply box, type hello world"),
            Some(Proposal::TypeText { target: Some(t), text }) if t == "reply box" && text == "hello world"
        ));
        assert!(matches!(
            literal_proposal("type_text", "Type rust tutorial into the search box"),
            Some(Proposal::TypeText { target: Some(t), text }) if t == "search box" && text == "rust tutorial"
        ));
        for p in [
            Proposal::Calculator,
            Proposal::Application("Brave".into()),
            Proposal::Close("Notepad".into()),
            Proposal::Resize {
                target: Some("Chrome".into()),
                action: "maximize".into(),
            },
            Proposal::Project,
            Proposal::Website("docs.rs".into()),
            Proposal::Settings,
            Proposal::Scroll(true),
            Proposal::Click("Send".into()),
            Proposal::PressKey("ctrl+shift+t".into()),
        ] {
            let key = p.routine_name().unwrap();
            let round = Proposal::from_routine(&key).unwrap();
            assert_eq!(round.kind(), p.kind());
            assert_eq!(round.argument(), p.argument());
        }
        assert!(
            matches!(literal_proposal("open_application", "Launch Spotify"), Some(Proposal::Application(s)) if s == "Spotify")
        );
        assert!(literal_proposal("open_application", "Open something").is_none());
    }

    #[test]
    fn splits_chained_commands_and_keeps_names_intact() {
        assert_eq!(
            split_command_chain("Type C and click enter"),
            vec!["Type C", "click enter"]
        );
        assert_eq!(
            split_command_chain("Type C and then click enter"),
            vec!["Type C", "click enter"]
        );
        assert_eq!(
            split_command_chain("Type C, then click enter"),
            vec!["Type C", "click enter"]
        );
        assert_eq!(
            split_command_chain("Open Notepad then type hello world"),
            vec!["Open Notepad", "type hello world"]
        );
        assert_eq!(
            split_command_chain("Type rock and roll and click enter"),
            vec!["Type rock and roll", "click enter"]
        );
        assert_eq!(
            split_command_chain("Play Simon and Garfunkel"),
            vec!["Play Simon and Garfunkel"]
        );
        assert_eq!(
            split_command_chain("Type rock and roll"),
            vec!["Type rock and roll"]
        );
        assert_eq!(
            split_command_chain("Fill the form and overwrite existing fields"),
            vec!["Fill the form and overwrite existing fields"]
        );
        let engine = defaults(Path::new("."));
        let chain = engine
            .propose("Type C and click enter", "")
            .unwrap()
            .unwrap();
        assert_eq!(chain.kind(), "chain");
        assert!(matches!(&chain, Proposal::Chain(steps) if steps.len() == 2
            && matches!(&steps[0], Proposal::TypeText { target: None, text } if text == "C")
            && matches!(&steps[1], Proposal::PressKey(k) if k == "enter")));
        assert_eq!(chain.label(), "Type into focused box: C\nPress Enter");
        let single = engine
            .propose("Type rock and roll", "")
            .unwrap()
            .unwrap();
        assert!(matches!(single, Proposal::TypeText { target: None, text } if text == "rock and roll"));
    }

    #[test]
    fn routes_and_parses_system_and_desktop_commands() {
        assert_eq!(route("Switch to VS Code"), Some("focus_window"));
        assert_eq!(route("Bring Chrome to the front"), Some("focus_window"));
        assert!(matches!(
            literal_proposal("focus_window", "Switch to VS Code"),
            Some(Proposal::Focus(s)) if s == "VS Code"
        ));
        assert!(matches!(
            literal_proposal("focus_window", "Bring Chrome to the front"),
            Some(Proposal::Focus(s)) if s == "Chrome"
        ));
        assert_eq!(route("Undo"), Some("undo_action"));
        assert_eq!(route("Reopen Notepad"), Some("reopen_application"));
        assert!(matches!(
            literal_proposal("reopen_application", "Reopen the Notepad"),
            Some(Proposal::Reopen(s)) if s == "Notepad"
        ));
        assert!(matches!(
            literal_proposal("reopen_application", "Reopen"),
            Some(Proposal::Undo)
        ));
        assert_eq!(route("Volume up"), Some("volume_control"));
        assert_eq!(route("Mute"), Some("volume_control"));
        assert!(matches!(
            literal_proposal("volume_control", "Turn down the volume"),
            Some(Proposal::Volume(a)) if a == "down"
        ));
        assert!(matches!(
            literal_proposal("volume_control", "Unmute"),
            Some(Proposal::Volume(a)) if a == "mute"
        ));
        assert_eq!(route("Pause"), Some("media_control"));
        assert_eq!(route("Next track"), Some("media_control"));
        assert!(matches!(
            literal_proposal("media_control", "Pause"),
            Some(Proposal::Media(a)) if a == "play_pause"
        ));
        assert!(matches!(
            literal_proposal("media_control", "Stop playback"),
            Some(Proposal::Media(a)) if a == "stop"
        ));
        assert_eq!(route("Lock the computer"), Some("lock_pc"));
        assert_eq!(route("Lock"), Some("lock_pc"));
        assert_eq!(route("Copy that"), Some("copy_clipboard"));
        assert_eq!(route("Paste"), Some("paste_clipboard"));
        assert_eq!(route("Run routine morning setup"), Some("run_routine"));
        assert!(matches!(
            literal_proposal("run_routine", "Run routine Morning Setup"),
            Some(Proposal::RunRoutine(s)) if s == "Morning Setup"
        ));
        // Window placement
        assert_eq!(route("Snap Chrome to the left"), Some("resize_window"));
        assert_eq!(
            route("Move Notepad to the next monitor"),
            Some("resize_window")
        );
        assert!(matches!(
            literal_proposal("resize_window", "Snap Chrome to the left"),
            Some(Proposal::Resize { target: Some(t), action }) if t == "Chrome" && action == "left"
        ));
        assert!(matches!(
            literal_proposal("resize_window", "Snap to the right"),
            Some(Proposal::Resize { target: None, action }) if action == "right"
        ));
        assert!(matches!(
            literal_proposal("resize_window", "Move Notepad to the next monitor"),
            Some(Proposal::Resize { target: Some(t), action }) if t == "Notepad" && action == "next-monitor"
        ));
        assert!(matches!(
            literal_proposal("resize_window", "Move Chrome to monitor 2"),
            Some(Proposal::Resize { target: Some(t), action }) if t == "Chrome" && action == "monitor:2"
        ));
        assert!(matches!(
            literal_proposal("resize_window", "Put the window on the left side"),
            Some(Proposal::Resize { target: None, action }) if action == "left"
        ));
        assert!(matches!(
            literal_proposal("resize_window", "Send it to the previous monitor"),
            Some(Proposal::Resize { target: None, action }) if action == "prev-monitor"
        ));
        // Reminders
        assert_eq!(
            literal_proposal("remind_me", "Remind me in 10 minutes to stretch"),
            Some(Proposal::Remind { seconds: 600, text: "stretch".into() })
        );
        assert_eq!(
            literal_proposal("remind_me", "Set a timer for 5m"),
            Some(Proposal::Remind { seconds: 300, text: "Reminder".into() })
        );
        assert_eq!(
            literal_proposal("remind_me", "Remind me in one hour to call mom"),
            Some(Proposal::Remind { seconds: 3600, text: "call mom".into() })
        );
        assert_eq!(
            literal_proposal("remind_me", "Remind me to drink water in 30 seconds"),
            Some(Proposal::Remind { seconds: 30, text: "drink water".into() })
        );
        assert_eq!(
            literal_proposal("remind_me", "Remind me in half an hour to stretch"),
            Some(Proposal::Remind { seconds: 1800, text: "stretch".into() })
        );
        assert_eq!(
            literal_proposal("remind_me", "Remind me in 1 hour and 30 minutes to stretch"),
            Some(Proposal::Remind { seconds: 5400, text: "stretch".into() })
        );
        assert_eq!(
            literal_proposal("remind_me", "Remind me in 10 minutes to take a minute to breathe"),
            Some(Proposal::Remind { seconds: 600, text: "take a minute to breathe".into() })
        );
        assert!(literal_proposal("remind_me", "Remind me").is_none());
        assert_eq!(format_duration(600), "10 minutes");
        assert_eq!(format_duration(5400), "1 hour 30 minutes");
        assert_eq!(format_duration(90), "1 minute 30 seconds");
        assert_eq!(
            Proposal::Remind { seconds: 600, text: "stretch".into() }.label(),
            "Remind in 10 minutes: stretch"
        );
    }
    #[test]
    fn routes_and_parses_music_profile_and_form_commands() {
        assert_eq!(route("Play Shape of You"), Some("play_music"));
        assert_eq!(route("Play songs by Adele"), Some("play_music"));
        assert_eq!(route("Play some music"), Some("media_control"));
        assert_eq!(route("Play music"), Some("media_control"));
        assert_eq!(route("Play"), Some("media_control"));
        assert!(matches!(
            literal_proposal("play_music", "Play Shape of You"),
            Some(Proposal::PlayMusic(q)) if q == "Shape of You"
        ));
        assert!(matches!(
            literal_proposal("play_music", "Play songs by Adele"),
            Some(Proposal::PlayMusic(q)) if q == "Adele"
        ));
        assert!(matches!(
            literal_proposal("play_music", "Play the song Hello on Spotify"),
            Some(Proposal::PlayMusic(q)) if q == "Hello"
        ));
        assert!(matches!(
            literal_proposal("play_music", "Play Simon and Garfunkel"),
            Some(Proposal::PlayMusic(q)) if q == "Simon and Garfunkel"
        ));
        assert!(literal_proposal("play_music", "Play some music").is_none());

        assert_eq!(
            route("Remember my email is john@example.com"),
            Some("update_profile")
        );
        assert_eq!(route("Save my phone number as 555 0100"), Some("update_profile"));
        assert_eq!(route("My email is john@example.com"), Some("update_profile"));
        assert_eq!(route("Forget my email"), Some("update_profile"));
        assert_eq!(route("Remember that tests run offline"), Some("remember_fact"));
        assert_eq!(
            literal_proposal("update_profile", "Remember my email is john@example.com"),
            Some(Proposal::ProfileUpdate {
                field: "email".into(),
                value: Some("john@example.com".into())
            })
        );
        assert_eq!(
            literal_proposal("update_profile", "Save my phone number as 555 0100"),
            Some(Proposal::ProfileUpdate {
                field: "phone".into(),
                value: Some("555 0100".into())
            })
        );
        let p = literal_proposal("update_profile", "Remember my email is john@example.com").unwrap();
        assert_eq!(p.argument(), Some("email"));
        assert!(!p.label().contains("john@example.com"));
        assert_eq!(
            literal_proposal("update_profile", "Forget my email"),
            Some(Proposal::ProfileUpdate {
                field: "email".into(),
                value: None
            })
        );

        assert_eq!(route("Fill the form"), Some("fill_form"));
        assert_eq!(route("Fill in the form for me"), Some("fill_form"));
        assert_eq!(route("Fill out my details"), Some("fill_form"));
        assert_eq!(route("Complete the form"), Some("fill_form"));
        assert_eq!(
            literal_proposal("fill_form", "Fill the form"),
            Some(Proposal::FillForm { overwrite: false })
        );
        assert_eq!(
            literal_proposal("fill_form", "Fill the form and replace existing text"),
            Some(Proposal::FillForm { overwrite: true })
        );
    }
    #[test]
    fn reads_json_after_log() {
        assert_eq!(
            parse_output(b"log\n{\"text\":\"hello\"}\n").unwrap()["text"],
            "hello"
        );
    }
    #[test]
    fn matches_wake_word_and_extracts_remainder() {
        assert_eq!(
            wake_word_match("NeedleDive.", "needledive"),
            Some(String::new())
        );
        assert_eq!(
            wake_word_match("NeedleDive, open Calculator", "needledive"),
            Some("open Calculator".into())
        );
        assert_eq!(
            wake_word_match("Hey needle dive open Notepad", "needledive"),
            Some("open Notepad".into())
        );
        assert_eq!(wake_word_match("Open Calculator", "needledive"), None);
        assert_eq!(wake_word_match("needlediver open app", "needledive"), None);
        assert_eq!(wake_word_match("hello", ""), None);
    }
    #[test]
    fn merges_learned_keywords_first_and_dedupes() {
        let learned = vec!["NeedleDive".to_owned(), "brave".to_owned()];
        let base = vec![
            "Brave".to_owned(),
            "Calculator".to_owned(),
            String::new(),
        ];
        assert_eq!(
            merge_keywords(&learned, base),
            vec!["NeedleDive", "brave", "Calculator"]
        );
        let many: Vec<String> = (0..300).map(|i| format!("term{i}")).collect();
        let merged = merge_keywords(&["Learned".to_owned()], many);
        assert_eq!(merged.len(), 256);
        assert_eq!(merged[0], "Learned");
        assert_eq!(merged[255], "term254");
    }
    #[test]
    fn matches_fuzzy_wake_word_variants_without_extra_trailing_letters() {
        assert_eq!(
            wake_word_match("need to dive open Notepad", "needledive"),
            Some("open Notepad".into())
        );
        assert_eq!(
            wake_word_match("Needle live, open Calculator", "needledive"),
            Some("open Calculator".into())
        );
        assert_eq!(
            wake_word_match("need a dive", "needledive"),
            Some(String::new())
        );
        assert_eq!(
            wake_word_match("needlediv open app", "needledive"),
            Some("open app".into())
        );
        // Actual Whistle output for a synthesized "Hey NeedleDive, open Brave browser".
        assert_eq!(
            wake_word_match("Hay NeedleDive, Open Brave Browser", "needledive"),
            Some("Open Brave Browser".into())
        );
        assert_eq!(wake_word_match("needlediver open app", "needledive"), None);
        assert_eq!(wake_word_match("call calculator", "calc"), None);
        assert_eq!(
            wake_word_match("calc open calculator", "calc"),
            Some("open calculator".into())
        );
    }
    #[test]
    fn audio_args_force_language_and_optional_keywords() {
        let speech = std::ffi::OsStr::new("whistle.cact");
        let wav = std::ffi::OsStr::new("clip.wav");
        let hints = std::ffi::OsStr::new("hints.txt");
        let args = audio_args(speech, "en", Some(hints), wav);
        let shown: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            shown,
            vec![
                "--model",
                "whistle.cact",
                "--audio-language",
                "en",
                "--audio-keywords",
                "hints.txt",
                "--audio",
                "clip.wav"
            ]
        );
        let auto = audio_args(speech, "  ", None, wav);
        assert!(!auto.iter().any(|a| *a == "--audio-language"));
        assert!(!auto.iter().any(|a| *a == "--audio-keywords"));
    }
    #[test]
    fn rejects_wrong_or_negated_app() {
        let call = json!({"function_calls":[{"name":"open_application","arguments":{"application":"Calculator"}}]});
        assert!(parse_proposal(&call, "Open Spotify").is_none());
        assert!(parse_proposal(&call, "Do not open Calculator").is_none());
        assert!(matches!(
            parse_proposal(&call, "Launch Calculator"),
            Some(Proposal::Calculator)
        ));
    }
    #[test]
    fn routes_broader_natural_phrasings() {
        assert_eq!(route("Show me the calculator"), Some("open_application"));
        assert_eq!(
            route("I want to open the calculator"),
            Some("open_application")
        );
        assert_eq!(route("Turn it up"), Some("volume_control"));
        assert_eq!(route("Make it louder"), Some("volume_control"));
        assert_eq!(route("Take me to youtube"), Some("open_website"));
        assert_eq!(route("Go back to Chrome"), Some("focus_window"));
        assert_eq!(route("Shut down Notepad"), Some("close_application"));
        assert_eq!(route("Shut down the computer"), None);
        assert_eq!(route("Restart Notepad"), Some("reopen_application"));
        assert_eq!(route("Open Notepad again"), Some("reopen_application"));
        assert_eq!(route("Scroll to the bottom"), Some("scroll_screen"));
        assert_eq!(route("Page up"), Some("scroll_screen"));
        assert_eq!(
            route("Don't forget that tests run offline"),
            Some("remember_fact")
        );
        assert_eq!(
            route("Make a note that tests run offline"),
            Some("remember_fact")
        );
        assert_eq!(route("Revert"), Some("undo_action"));
        assert_eq!(route("Take that back"), Some("undo_action"));
        assert_eq!(route("What's on my screen"), Some("read_screen"));
        assert_eq!(
            route("Put hello world in the search box"),
            Some("type_text")
        );
        assert_eq!(route("Next video"), Some("media_control"));
        assert_eq!(route("Skip this song"), Some("media_control"));
        assert_eq!(route("Move to the next song"), Some("media_control"));
        assert_eq!(route("Select the red button"), Some("click_element"));
        assert_eq!(route("Choose the C option"), Some("click_element"));
        assert_eq!(
            route("Please open the calculator for me"),
            Some("open_application")
        );
        assert_eq!(route("Open Chrome please"), Some("open_application"));
        assert_eq!(
            route("I want to play Shape of You"),
            Some("play_music")
        );
        assert!(matches!(
            literal_proposal("open_website", "Take me to youtube"),
            Some(Proposal::Website(s)) if s == "youtube.com"
        ));
        assert!(matches!(
            literal_proposal("focus_window", "Go back to Chrome"),
            Some(Proposal::Focus(s)) if s == "Chrome"
        ));
        assert!(matches!(
            literal_proposal("close_application", "Shut down Notepad"),
            Some(Proposal::Close(s)) if s == "Notepad"
        ));
        assert!(matches!(
            literal_proposal("reopen_application", "Restart Notepad"),
            Some(Proposal::Reopen(s)) if s == "Notepad"
        ));
        assert!(matches!(
            literal_proposal("reopen_application", "Open Notepad again"),
            Some(Proposal::Reopen(s)) if s == "Notepad"
        ));
        assert!(matches!(
            literal_proposal("remember_fact", "Don't forget that tests run offline"),
            Some(Proposal::Remember(s)) if s == "tests run offline"
        ));
        assert!(matches!(
            literal_proposal("remember_fact", "Make a note that tests run offline"),
            Some(Proposal::Remember(s)) if s == "tests run offline"
        ));
        assert!(matches!(
            literal_proposal("scroll_screen", "Scroll to the bottom"),
            Some(Proposal::Scroll(true))
        ));
        assert!(matches!(
            literal_proposal("type_text", "Put hello world in the search box"),
            Some(Proposal::TypeText { target: Some(t), text }) if t == "search box" && text == "hello world"
        ));
        assert!(matches!(
            literal_proposal("click_element", "Choose the C option"),
            Some(Proposal::Click(s)) if s == "C"
        ));
        assert!(matches!(
            literal_proposal("media_control", "Move to the next song"),
            Some(Proposal::Media(s)) if s == "next"
        ));
        assert!(matches!(
            literal_proposal("volume_control", "Turn it up"),
            Some(Proposal::Volume(s)) if s == "up"
        ));
        assert!(matches!(
            literal_proposal("open_application", "Show me the calculator"),
            Some(Proposal::Calculator)
        ));
    }
    #[test]
    fn parses_full_catalog_fallback_with_guards() {
        let volume = json!({
            "function_calls": [{"name": "volume_control", "arguments": {"action": "up"}}],
            "confidence": 0.68,
            "validation": {"negation": false}
        });
        assert!(matches!(
            parse_full_catalog(&volume, "turn on the volume"),
            Some(Proposal::Volume(a)) if a == "up"
        ));
        let screen = json!({
            "function_calls": [{"name": "read_screen", "arguments": {}}],
            "confidence": 0.65
        });
        assert!(matches!(
            parse_full_catalog(&screen, "what is my screen showing"),
            Some(Proposal::Screen)
        ));
        let low = json!({
            "function_calls": [{"name": "volume_control", "arguments": {"action": "up"}}],
            "confidence": 0.12
        });
        assert!(parse_full_catalog(&low, "turn on the volume").is_none());
        let negated = json!({
            "function_calls": [{"name": "read_screen", "arguments": {}}],
            "confidence": 0.9,
            "validation": {"negation": true}
        });
        assert!(parse_full_catalog(&negated, "show me my screen").is_none());
        let cancel = json!({
            "function_calls": [{"name": "open_application", "arguments": {"application": "calculator"}}],
            "confidence": 0.9
        });
        assert!(parse_full_catalog(&cancel, "Cancel opening Calculator").is_none());
        let resize = json!({
            "function_calls": [{"name": "resize_window", "arguments": {"action": "next"}}],
            "confidence": 0.3
        });
        assert!(parse_full_catalog(&resize, "move to the next song").is_none());
        let close = json!({
            "function_calls": [{"name": "close_application", "arguments": {"application": "computer"}}],
            "confidence": 0.9
        });
        assert!(parse_full_catalog(&close, "shut down the computer").is_none());
        let shutdown = json!({
            "function_calls": [{"name": "lock_pc", "arguments": {}}],
            "confidence": 0.9
        });
        assert!(parse_full_catalog(&shutdown, "shut down the computer").is_none());
        let lax = json!({
            "function_calls": [{"name": "open_file", "arguments": {"path": "calculator"}}],
            "confidence": 0.43
        });
        assert!(parse_full_catalog(&lax, "give me the calculator").is_none());
        let click = json!({
            "function_calls": [{"name": "click_element", "arguments": {"name": "red button"}}],
            "confidence": 0.5
        });
        assert!(matches!(
            parse_full_catalog(&click, "click the red button"),
            Some(Proposal::Click(s)) if s == "red"
        ));
        let multi = json!({
            "function_calls": [
                {"name": "read_screen", "arguments": {}},
                {"name": "lock_pc", "arguments": {}}
            ],
            "confidence": 0.9
        });
        assert!(parse_full_catalog(&multi, "lock my screen").is_none());
    }
}
