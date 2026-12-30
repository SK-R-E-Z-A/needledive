use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

const TOOLS: &str = include_str!("../assets/tools.json");

#[derive(Clone, Debug)]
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
}
impl Proposal {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Calculator | Self::Notepad | Self::Application(_) => "open_application",
            Self::Close(_) => "close_application",
            Self::Resize { .. } => "resize_window",
            Self::Click(_) => "click_element",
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
            | Self::Remember(s) => Some(s),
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
    text.to_owned()
}
fn route(request: &str) -> Option<&'static str> {
    let cleaned = clean_command(request);
    let n = normalized(&cleaned);
    let starts = |s: &str| n == s || n.starts_with(&format!("{s} "));
    let has = |s: &str| mentioned(request, s);
    if starts("cancel")
        || ["do not", "don t", "never", "not open"]
            .iter()
            .any(|s| has(s))
    {
        return None;
    }
    if starts("remember") || starts("note that") || starts("keep in mind") {
        return Some("remember_fact");
    }
    if (starts("scroll up") || starts("scroll down")) && !mentioned(request, "and") {
        return Some("scroll_screen");
    }
    if (starts("close") || starts("quit") || starts("exit")) && !mentioned(request, "and") {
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
    if (starts("click") || starts("press") || starts("tap")) && !mentioned(request, "and") {
        return Some("click_element");
    }
    if (starts("type") || starts("in the") || starts("in "))
        && (starts("type") || has("type") || has("write"))
    {
        return Some("type_text");
    }
    if (starts("search") || starts("find") || starts("look for") || starts("locate"))
        && (has("project") || has("workspace") || has("files"))
    {
        return Some("search_project");
    }
    if (starts("read")
        || starts("describe")
        || starts("scan")
        || starts("what is on")
        || starts("tell me what is on"))
        && has("screen")
    {
        return Some("read_screen");
    }
    if !(starts("open")
        || starts("launch")
        || starts("start")
        || starts("bring up")
        || starts("run")
        || starts("fire up")
        || starts("show")
        || starts("reveal")
        || starts("browse")
        || starts("view")
        || starts("visit")
        || starts("go to")
        || starts("navigate to"))
    {
        return None;
    }
    if has("settings") {
        return Some("open_settings");
    }
    if (has("project") || has("workspace")) && !has("file") && !has("files") {
        return Some("open_project");
    }
    let lower = request.to_lowercase();
    if starts("visit")
        || starts("go to")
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
            if n.starts_with("scroll down") {
                Some(Proposal::Scroll(true))
            } else if n.starts_with("scroll up") {
                Some(Proposal::Scroll(false))
            } else {
                None
            }
        }
        "close_application" => {
            let name = ["close ", "quit ", "exit "]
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
            let name = name.trim_end_matches(['.', ',', '?', '!']).trim();
            match normalized(name).as_str() {
                "" | "it" | "anything" | "something" | "that" | "app" | "application" => None,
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
        "click_element" => {
            let name = ["click on ", "click ", "press ", "tap "]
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
            let name = if name.len() > 7 && name[name.len() - 7..].eq_ignore_ascii_case(" button") {
                name[..name.len() - 7].trim()
            } else {
                name
            };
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
                for sep in [", type ", " type ", ", write ", " write "] {
                    if let Some(idx) = lower.find(sep) {
                        let target = clean_box(&rest[..idx]);
                        let body = clean_text(&rest[idx + sep.len()..])?;
                        return Some(Proposal::TypeText { target, text: body });
                    }
                }
            }
            // Pattern 2: "type|write <text> into|in [the] <box>" or "type <text>"
            let rest = ["type ", "write "].iter().find_map(|p| after(p))?;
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
                "browse the folder ",
                "browse folder ",
                "open the folder ",
                "open folder ",
                "show the folder ",
                "show folder ",
            ]
            .iter()
            .find_map(|p| after(p))?;
            (!path.is_empty() && !mentioned(path, "and") && !mentioned(path, "or"))
                .then(|| Proposal::Folder(path.to_owned()))
        }
        "open_website" => {
            let url = ["navigate to ", "go to ", "visit ", "open "]
                .iter()
                .find_map(|p| after(p))?;
            (!url.is_empty() && !url.contains(' ')).then(|| Proposal::Website(url.to_owned()))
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
                "launch ",
                "start ",
                "run ",
                "open up ",
                "open ",
                "show ",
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
        "remember_fact" => {
            let fact = ["remember ", "note that ", "keep in mind "]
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
        "remember_fact" => {
            let fact = args.get("fact")?.as_str()?.trim();
            if args.len() == 1 && !fact.is_empty() && fact.chars().count() <= 2000 {
                Some(Proposal::Remember(fact.to_owned()))
            } else {
                None
            }
        }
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
        let Some(kind) = route(text) else {
            return Ok(None);
        };
        if matches!(
            kind,
            "scroll_screen"
                | "open_application"
                | "open_settings"
                | "close_application"
                | "resize_window"
                | "click_element"
                | "type_text"
        ) {
            return Ok(literal_proposal(kind, text));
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
                Ok(literal.or(proposed))
            }
            Err(_) if literal.is_some() => Ok(literal),
            Err(error) => Err(error),
        }
    }
}
pub fn defaults(root: &Path) -> Cactus {
    Cactus {
        runner: root.join("runtime/cactus.exe"),
        speech: root.join("models/whistle.cact"),
        command: root.join("models/needle3.cact"),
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
}
