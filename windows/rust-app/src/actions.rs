use crate::profile::{FormField, Profile};
use serde::Deserialize;
use std::os::windows::process::CommandExt;
use std::{
    ffi::OsStr,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_WHEEL, MOUSEINPUT,
};
use windows_sys::Win32::UI::{
    Shell::ShellExecuteW,
    WindowsAndMessaging::{
        GetCursorPos, GetForegroundWindow, IsWindow, PostMessageW, SetCursorPos, SetWindowPos,
        ShowWindow, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SW_MAXIMIZE, SW_MINIMIZE,
        SW_RESTORE, SW_SHOWNORMAL, WM_CLOSE,
    },
};

pub const SETTINGS_PAGES: &[(&str, &str)] = &[
    ("display", "ms-settings:display"),
    ("sound", "ms-settings:sound"),
    ("storage", "ms-settings:storagesense"),
    ("apps", "ms-settings:appsfeatures"),
    ("default apps", "ms-settings:defaultapps"),
    ("personalization", "ms-settings:personalization"),
    ("themes", "ms-settings:themes"),
    ("date and time", "ms-settings:dateandtime"),
    ("language", "ms-settings:regionlanguage"),
    ("notifications", "ms-settings:notifications"),
    ("bluetooth", "ms-settings:bluetooth"),
    ("about", "ms-settings:about"),
];

pub fn settings_page(page: &str) -> Result<String, String> {
    let uri = SETTINGS_PAGES
        .iter()
        .find(|(name, _)| *name == page)
        .map(|(_, uri)| *uri)
        .ok_or("Unknown Windows Settings page")?;
    open(OsStr::new(uri))?;
    Ok(format!("Opened Windows {page} settings"))
}

/// Scrolls the window under the pointer. Wheel input goes to whatever window is
/// beneath the cursor, which may be the always-on-top orb the user just clicked,
/// so when `target` (the previous external window's center) is given the pointer
/// is moved there for the scroll and put back afterwards.
pub fn scroll(down: bool, target: Option<(i32, i32)>) -> Result<String, String> {
    let saved = unsafe {
        let mut point = POINT { x: 0, y: 0 };
        (GetCursorPos(&mut point) != 0).then_some((point.x, point.y))
    };
    if let Some((x, y)) = target {
        unsafe { SetCursorPos(x, y) };
        std::thread::sleep(Duration::from_millis(80));
    }
    let mut all_sent = true;
    for notch in 0..4 {
        if notch > 0 {
            std::thread::sleep(Duration::from_millis(25));
        }
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: if down { (-120i32) as u32 } else { 120 },
                    dwFlags: MOUSEEVENTF_WHEEL,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let sent = unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) };
        all_sent &= sent == 1;
    }
    if target.is_some() {
        std::thread::sleep(Duration::from_millis(80));
    }
    if let Some((x, y)) = saved {
        unsafe { SetCursorPos(x, y) };
    }
    if all_sent {
        Ok(format!("Scrolled {}", if down { "down" } else { "up" }))
    } else {
        Err("Windows did not accept the scroll input.".into())
    }
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct InstalledApp {
    name: String,
    #[serde(rename = "AppID")]
    app_id: String,
    #[serde(default)]
    executable: bool,
}
fn app_cache() -> &'static Mutex<Option<(Instant, Vec<InstalledApp>)>> {
    static APPS: OnceLock<Mutex<Option<(Instant, Vec<InstalledApp>)>>> = OnceLock::new();
    APPS.get_or_init(|| Mutex::new(None))
}
fn discover_apps() -> Result<Vec<InstalledApp>, String> {
    let script = include_str!("installed-apps.ps1");
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("Could not read Windows application names".into());
    }
    let mut list: Vec<InstalledApp> =
        serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let mut browsers = std::collections::HashSet::new();
    list.retain(|app| browser_family(&app.name).is_none_or(|(family, _)| browsers.insert(family)));
    Ok(list)
}
fn apps() -> Result<Vec<InstalledApp>, String> {
    let mut cache = app_cache().lock().map_err(|e| e.to_string())?;
    if let Some((at, apps)) = cache.as_ref() {
        if at.elapsed() < Duration::from_secs(300) {
            return Ok(apps.clone());
        }
    }
    let list = discover_apps()?;
    *cache = Some((Instant::now(), list.clone()));
    Ok(list)
}
pub fn refresh_apps() -> Result<Vec<String>, String> {
    let list = discover_apps()?;
    let names = list.iter().map(|a| a.name.clone()).collect();
    *app_cache().lock().map_err(|e| e.to_string())? = Some((Instant::now(), list));
    Ok(names)
}

fn title_segments(title: &str) -> Vec<String> {
    title
        .replace(" | ", " - ")
        .replace(" — ", " - ")
        .split(" - ")
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn speech_keywords() -> Vec<String> {
    let mut words = Vec::new();
    // Installed app names go first so noisy open-window titles cannot crowd them out.
    if let Ok(list) = apps() {
        for app in &list {
            if let Some((family, _)) = browser_family(&app.name) {
                let title = format!("{}{}", &family[..1].to_uppercase(), &family[1..]);
                words.push(format!("{title} browser"));
                words.push(app.name.clone());
            }
        }
        words.extend(list.iter().map(|a| a.name.clone()));
    }
    if let Ok(windows) = running_windows() {
        for win in &windows {
            if is_protected_process(&win.process_name) {
                continue;
            }
            words.push(win.process_name.clone());
            for seg in title_segments(&win.main_window_title) {
                if seg.chars().count() <= 40 {
                    words.push(seg);
                }
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    words
        .into_iter()
        .filter(|s| {
            !s.is_empty()
                && s.chars().count() <= 60
                && !s.chars().any(char::is_control)
                && seen.insert(norm(s))
        })
        .take(256)
        .collect()
}
fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}
pub fn open(target: &OsStr) -> Result<(), String> {
    let operation = wide(OsStr::new("open"));
    let target = wide(target);
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        Err(format!(
            "Windows could not open the target ({})",
            result as isize
        ))
    } else {
        Ok(())
    }
}
fn norm(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn browser_family(name: &str) -> Option<(&'static str, &'static [&'static str])> {
    let n = norm(name);
    let families: &[(&str, &[&str])] = &[
        (
            "brave",
            &[
                "brave",
                "brave browser",
                "brave web browser",
                "brayv browser",
                "breathe browser",
                "breathe",
                "breath browser",
                "breath",
            ],
        ),
        (
            "chrome",
            &[
                "google chrome",
                "chrome",
                "chrome browser",
                "google chrome browser",
            ],
        ),
        (
            "edge",
            &["microsoft edge", "edge", "edge browser", "msedge"],
        ),
        (
            "firefox",
            &["mozilla firefox", "firefox", "firefox browser"],
        ),
        ("opera", &["opera", "opera browser"]),
        ("vivaldi", &["vivaldi", "vivaldi browser"]),
    ];
    families
        .iter()
        .find(|(_, aliases)| {
            aliases.iter().any(|a| *a == n)
                && !matches!(
                    n.as_str(),
                    "breathe" | "breathe browser" | "breath" | "breath browser" | "brayv browser"
                )
        })
        .map(|(family, aliases)| (*family, *aliases))
}

fn aliases(name: &str) -> Vec<String> {
    let mut result = vec![norm(name)];
    if let Some((_, family)) = browser_family(name) {
        result.extend(family.iter().map(|s| s.to_string()));
    }
    result
}

#[cfg(test)]
fn voice_match(query: &str, names: &[String]) -> Option<String> {
    voice_match_within(query, names, 2)
}

fn voice_match_within(query: &str, names: &[String], max: usize) -> Option<String> {
    let query = norm(query);
    if query.len() < 4 || query.len() > 60 || query == "browser" || query == "web browser" {
        return None;
    }
    let mut scores: Vec<_> = names
        .iter()
        .map(|name| {
            let score = aliases(name)
                .iter()
                .map(|alias| distance(&query, alias))
                .min()
                .unwrap_or(usize::MAX);
            (score, name)
        })
        .collect();
    scores.sort_by_key(|(score, _)| *score);
    let (best, name) = scores.first()?;
    if *best > max
        || scores
            .iter()
            .skip(1)
            .any(|(score, other)| *score == *best && norm(other) != norm(name))
    {
        return None;
    }
    Some((*name).clone())
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let old = row[j + 1];
            row[j + 1] = (row[j] + 1)
                .min(old + 1)
                .min(diagonal + usize::from(x != *y));
            diagonal = old;
        }
    }
    row[b.len()]
}

fn normalize_misheard_close_verb(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    for bad in ["cloud's ", "clouds ", "clothes ", "claws ", "cloes "] {
        if lower.starts_with(bad) {
            return Some(format!("Close {}", text[bad.len()..].trim()));
        }
    }
    None
}

fn match_voice_window(query: &str, windows: &[RunningWindow]) -> Option<String> {
    match_voice_window_within(query, windows, 2)
}

fn match_voice_window_within(
    query: &str,
    windows: &[RunningWindow],
    max: usize,
) -> Option<String> {
    let q = norm(query);
    if q.len() < 4 || q.len() > 60 {
        return None;
    }
    let mut candidates: Vec<(String, isize)> = Vec::new();
    for win in windows {
        if is_protected_process(&win.process_name) {
            continue;
        }
        candidates.push((win.process_name.clone(), win.hwnd));
        for seg in title_segments(&win.main_window_title) {
            if seg.chars().count() <= 60 {
                candidates.push((seg, win.hwnd));
            }
        }
    }
    // 1. Exact or fuzzy match against window process names / title segments.
    let mut fuzzy: Vec<(usize, &str, isize)> = candidates
        .iter()
        .map(|(name, hwnd)| {
            let best = aliases(name)
                .iter()
                .map(|a| distance(&q, a))
                .min()
                .unwrap_or(usize::MAX);
            (best, name.as_str(), *hwnd)
        })
        .collect();
    fuzzy.sort_by_key(|(d, _, _)| *d);
    if let Some((best, name, hwnd)) = fuzzy.first().copied() {
        if best <= max
            && !fuzzy
                .iter()
                .skip(1)
                .any(|(d, _, other_hwnd)| *d == best && *other_hwnd != hwnd)
        {
            return Some(name.to_owned());
        }
    }
    // 2. Unique substring match against title segments / process names (e.g. "book" -> "Facebook").
    let mut subs: Vec<(&str, isize)> = candidates
        .iter()
        .filter(|(name, _)| norm(name).contains(&q))
        .map(|(name, hwnd)| (name.as_str(), *hwnd))
        .collect();
    subs.sort_by_key(|(_, hwnd)| *hwnd);
    subs.dedup_by_key(|(_, hwnd)| *hwnd);
    if subs.len() == 1 {
        return Some(subs[0].0.to_owned());
    }
    None
}

fn correct_voice_close_with(text: &str, windows: &[RunningWindow]) -> Option<String> {
    let cleaned = crate::cactus::clean_command(text);
    let normalized_text = normalize_misheard_close_verb(&cleaned).unwrap_or(cleaned);
    let lower = normalized_text.to_lowercase();
    let (prefix, verb_label) = [
        ("close ", "Close"),
        ("quit ", "Close"),
        ("exit ", "Close"),
        ("maximize ", "Maximize"),
        ("minimize ", "Minimize"),
        ("restore ", "Restore"),
    ]
    .iter()
    .find(|(p, _)| lower.starts_with(*p))?;
    let raw = normalized_text
        .get(prefix.len()..)?
        .trim()
        .trim_end_matches(['.', ',', '?', '!']);
    let query = raw.strip_prefix("like ").unwrap_or(raw);
    let query = query.strip_prefix("the ").unwrap_or(query);
    let query = query.strip_suffix(" please").unwrap_or(query);
    if query.contains(['\\', '/', ':']) || norm(query).contains(" and ") {
        return None;
    }
    let matched = match_voice_window(query, windows)?;
    if norm(query) == norm(&matched) && *verb_label == "Close" {
        return None;
    }
    Some(format!("{verb_label} {matched}"))
}

/// Edit distance that counts an adjacent transposition ("cloes", "opne") as
/// one edit, used only for recovering misheard command verbs.
fn osa_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in dp.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(dp[i - 2][j - 2] + 1);
            }
            dp[i][j] = best;
        }
    }
    dp[a.len()][b.len()]
}

/// Canonical command verbs accepted when the leading word is misheard
/// ("oppen", "opeen", "cloes", ...). Exact matches win; otherwise a unique
/// verb within one edit (two for long verbs like maximize/minimize) is used.
fn canonical_command_verb(word: &str) -> Option<&'static str> {
    let w = norm(word);
    if w.len() < 3 {
        return None;
    }
    const VERBS: &[(&str, &str)] = &[
        ("open", "open"),
        ("launch", "open"),
        ("start", "open"),
        ("run", "open"),
        ("fire", "open"),
        ("close", "close"),
        ("quit", "close"),
        ("exit", "close"),
        ("shut", "close"),
        ("maximize", "maximize"),
        ("maximise", "maximize"),
        ("minimize", "minimize"),
        ("minimise", "minimize"),
        ("restore", "restore"),
    ];
    if let Some((_, canon)) = VERBS.iter().find(|(v, _)| *v == w) {
        return Some(canon);
    }
    let mut best_distance = usize::MAX;
    let mut best: Option<&'static str> = None;
    let mut tie = false;
    for (verb, canon) in VERBS {
        let limit = if verb.len() >= 7 { 2 } else { 1 };
        let d = osa_distance(&w, verb);
        if d > limit || d > best_distance {
            continue;
        }
        if d < best_distance {
            best_distance = d;
            best = Some(canon);
            tie = false;
        } else if best != Some(*canon) {
            tie = true;
        }
    }
    if tie {
        None
    } else {
        best
    }
}

fn split_voice_verb(text: &str) -> Option<(&'static str, &str)> {
    let trimmed = text.trim();
    let end = trimmed.find(char::is_whitespace)?;
    let verb = canonical_command_verb(&trimmed[..end])?;
    let rest = trimmed[end..].trim();
    (!rest.is_empty()).then_some((verb, rest))
}

fn clean_target(raw: &str) -> &str {
    let raw = raw.trim().trim_end_matches(['.', ',', '?', '!']);
    let query = raw.strip_prefix("like ").unwrap_or(raw);
    let query = query.strip_prefix("the ").unwrap_or(query);
    query.strip_suffix(" please").unwrap_or(query)
}

fn app_name_candidates() -> Vec<String> {
    let mut names = vec!["Notepad".to_owned(), "Calculator".to_owned()];
    if let Ok(list) = apps() {
        names.extend(list.iter().map(|a| a.name.clone()));
    }
    names
}

fn match_open_target_within(query: &str, names: &[String], max: usize) -> Option<String> {
    if query.is_empty() || query.contains(['\\', '/', ':']) || norm(query).contains(" and ") {
        return None;
    }
    voice_match_within(query, names, max)
        .or_else(|| query.strip_prefix("it ").and_then(|q| voice_match_within(q, names, max)))
}

/// Recovers a misheard opening verb ("oppen notion", "opeen notion").
fn voice_open_fuzzy(trimmed: &str, names: &[String]) -> Option<String> {
    let first = trimmed.split_whitespace().next()?;
    if ["open", "launch", "start", "bring", "run", "fire"]
        .iter()
        .any(|v| first.eq_ignore_ascii_case(v))
    {
        return None;
    }
    let (verb, rest) = split_voice_verb(trimmed)?;
    if verb != "open" {
        return None;
    }
    let query = clean_target(rest);
    match_open_target_within(query, names, 2).map(|name| format!("Open {name}"))
}

/// Recovers a misheard window verb ("cloes Chrome", "maximise Notepad").
fn voice_window_fuzzy(trimmed: &str, windows: &[RunningWindow]) -> Option<String> {
    let first = trimmed.split_whitespace().next()?;
    if ["close", "quit", "exit", "maximize", "minimize", "restore"]
        .iter()
        .any(|v| first.eq_ignore_ascii_case(v))
    {
        return None;
    }
    let (verb, rest) = split_voice_verb(trimmed)?;
    let label = match verb {
        "close" => "Close",
        "maximize" => "Maximize",
        "minimize" => "Minimize",
        "restore" => "Restore",
        _ => return None,
    };
    let query = clean_target(rest);
    match_voice_window(query, windows).map(|name| format!("{label} {name}"))
}

/// True when two unrecognized transcripts look like variants of the same
/// spoken request ("oppen notion" / "opeen notion").
pub fn similar_transcripts(a: &str, b: &str) -> bool {
    let a = norm(&crate::cactus::clean_command(a));
    let b = norm(&crate::cactus::clean_command(b));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    let (long, short) = if a.len() >= b.len() { (&a, &b) } else { (&b, &a) };
    if short.len() < 3 || long.len() > 80 {
        return false;
    }
    let limit = (long.len() / 4).clamp(2, 5);
    long.len() - short.len() <= limit && distance(&a, &b) <= limit
}

/// Resolves a cluster of similar unrecognized transcripts by majority vote:
/// at least two variants must agree on the same fuzzy verb + app/window match
/// (one edit more tolerant than single-shot correction).
fn resolve_similar_commands_with(
    texts: &[String],
    names: &[String],
    windows: &[RunningWindow],
) -> Option<String> {
    if texts.len() < 2 {
        return None;
    }
    let mut votes: Vec<(String, usize)> = Vec::new();
    for text in texts {
        let trimmed = crate::cactus::clean_command(text);
        let Some((verb, rest)) = split_voice_verb(&trimmed) else {
            continue;
        };
        let query = clean_target(rest);
        let command = match verb {
            "open" => match_open_target_within(query, names, 3).map(|name| format!("Open {name}")),
            other => {
                let label = match other {
                    "close" => "Close",
                    "maximize" => "Maximize",
                    "minimize" => "Minimize",
                    "restore" => "Restore",
                    _ => continue,
                };
                match_voice_window_within(query, windows, 3)
                    .map(|name| format!("{label} {name}"))
            }
        };
        if let Some(command) = command {
            if let Some(entry) = votes.iter_mut().find(|(c, _)| norm(c) == norm(&command)) {
                entry.1 += 1;
            } else {
                votes.push((command, 1));
            }
        }
    }
    votes.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    let (best, count) = votes.first()?;
    if *count < 2 || votes.get(1).is_some_and(|(_, c)| c == count) {
        return None;
    }
    Some(best.clone())
}

/// Majority-vote interpretation for a cluster of similar unrecognized
/// voice transcripts using the installed apps and open windows.
pub fn resolve_similar_commands(texts: &[String]) -> Option<String> {
    let names = app_name_candidates();
    let windows = running_windows().unwrap_or_default();
    resolve_similar_commands_with(texts, &names, &windows)
}

pub fn correct_voice_app(text: &str) -> String {
    let trimmed = crate::cactus::clean_command(text);
    let lower = trimmed.to_lowercase();
    let mut names: Option<Vec<String>> = None;
    if let Some(open_prefix) = [
        "open up ",
        "open ",
        "launch ",
        "start ",
        "bring up ",
        "run ",
        "fire up ",
    ]
    .iter()
    .find(|p| lower.starts_with(**p))
    {
        if let Some(raw) = trimmed.get(open_prefix.len()..) {
            let query = clean_target(raw);
            let names = names.get_or_insert_with(app_name_candidates);
            if let Some(name) = match_open_target_within(query, names, 2) {
                if norm(query) != norm(&name) {
                    return format!("Open {name}");
                }
                return text.to_owned();
            }
        }
    }
    let first = trimmed.split_whitespace().next().unwrap_or("");
    let misheard_open = !["open", "launch", "start", "bring", "run", "fire"]
        .iter()
        .any(|v| first.eq_ignore_ascii_case(v))
        && split_voice_verb(&trimmed).is_some_and(|(verb, _)| verb == "open");
    if misheard_open {
        let names = names.get_or_insert_with(app_name_candidates);
        if let Some(corrected) = voice_open_fuzzy(&trimmed, names) {
            return corrected;
        }
    }
    if let Ok(windows) = running_windows() {
        if let Some(corrected) = correct_voice_close_with(text, &windows) {
            return corrected;
        }
        if let Some(corrected) = voice_window_fuzzy(&trimmed, &windows) {
            return corrected;
        }
    }
    text.to_owned()
}
pub fn open_application(name: &str) -> Result<String, String> {
    let query = norm(name);
    if query.is_empty() {
        return Err("Enter an application name.".into());
    }
    let list = apps()?;
    let mut matches: Vec<_> = list.iter().filter(|a| norm(&a.name) == query).collect();
    if matches.is_empty() {
        matches = list
            .iter()
            .filter(|a| aliases(&a.name).contains(&query))
            .collect();
    }
    if matches.is_empty() {
        let term = format!(" {query} ");
        matches = list
            .iter()
            .filter(|a| format!(" {} ", norm(&a.name)).contains(&term))
            .collect();
    }
    matches.sort_by(|a, b| a.name.cmp(&b.name));
    matches.dedup_by(|a, b| a.app_id == b.app_id);
    match matches.as_slice() {
        [app] => {
            if app.executable {
                open(OsStr::new(&app.app_id))?;
            } else {
                open(OsStr::new(&format!("shell:AppsFolder\\{}", app.app_id)))?;
            }
            Ok(format!("Opened {}", app.name))
        }
        [] => Err(format!("No installed Start menu app matches “{name}”.")),
        _ => Err(format!(
            "Several apps match: {}. Use the full name.",
            matches
                .iter()
                .take(6)
                .map(|a| a.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}
pub fn path_target(value: &str, project: &str, directory: bool) -> Result<String, String> {
    let p = PathBuf::from(value);
    let p = if p.is_absolute() {
        p
    } else if !project.is_empty() {
        Path::new(project).join(p)
    } else {
        return Err("Set a project folder or provide a full path.".into());
    };
    if (directory && !p.is_dir()) || (!directory && !p.is_file()) {
        return Err(format!("{} was not found.", p.display()));
    }
    open(p.as_os_str())?;
    Ok(format!("Opened {}", p.display()))
}
pub fn website(value: &str) -> Result<String, String> {
    let url = url::Url::parse(value)
        .or_else(|_| url::Url::parse(&format!("https://{value}")))
        .map_err(|_| "Enter a website address.".to_string())?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err("Only HTTP and HTTPS websites are supported.".into());
    }
    open(OsStr::new(url.as_str()))?;
    Ok(format!("Opened {}", url))
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RunningWindow {
    id: u32,
    process_name: String,
    main_window_title: String,
    hwnd: isize,
}

fn running_windows() -> Result<Vec<RunningWindow>, String> {
    let script = r#"@(Get-Process | Where-Object { $_.MainWindowHandle -ne 0 } | ForEach-Object { [PSCustomObject]@{ Id = $_.Id; ProcessName = $_.ProcessName; MainWindowTitle = $_.MainWindowTitle; Hwnd = [int64]$_.MainWindowHandle } }) | ConvertTo-Json -Compress"#;
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("Could not read running Windows applications.".into());
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if text.is_empty() || text == "null" {
        return Ok(vec![]);
    }
    if text.starts_with('[') {
        serde_json::from_str(&text).map_err(|e| e.to_string())
    } else {
        let single: RunningWindow = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        Ok(vec![single])
    }
}

fn is_protected_process(process_name: &str) -> bool {
    matches!(
        process_name.to_lowercase().as_str(),
        "explorer"
            | "dwm"
            | "csrss"
            | "winlogon"
            | "services"
            | "lsass"
            | "system"
            | "needledive-windows"
    )
}

fn match_window<'a>(query: &str, windows: &'a [RunningWindow]) -> Result<&'a RunningWindow, String> {
    let q = norm(query);
    if q.is_empty() {
        return Err("Name the running application.".into());
    }
    let allowed: Vec<&RunningWindow> = windows
        .iter()
        .filter(|w| !is_protected_process(&w.process_name))
        .collect();
    let mut matches: Vec<&RunningWindow> = allowed
        .iter()
        .copied()
        .filter(|w| norm(&w.process_name) == q || norm(&w.main_window_title) == q)
        .collect();
    if matches.is_empty() {
        matches = allowed
            .iter()
            .copied()
            .filter(|w| {
                aliases(&w.process_name).contains(&q)
                    || aliases(&w.main_window_title).contains(&q)
                    || browser_family(&w.process_name).is_some_and(|(_, al)| al.contains(&q.as_str()))
            })
            .collect();
    }
    if matches.is_empty() {
        let term = format!(" {q} ");
        matches = allowed
            .iter()
            .copied()
            .filter(|w| {
                format!(" {} ", norm(&w.process_name)).contains(&term)
                    || format!(" {} ", norm(&w.main_window_title)).contains(&term)
            })
            .collect();
    }
    matches.sort_by_key(|w| w.hwnd);
    matches.dedup_by_key(|w| w.hwnd);
    match matches.as_slice() {
        [win] => Ok(win),
        [] => Err(format!("No running window matches “{query}”.")),
        _ => Err(format!(
            "Several running windows match “{query}”: {}. Be more specific.",
            matches
                .iter()
                .take(4)
                .map(|w| if w.main_window_title.is_empty() {
                    w.process_name.as_str()
                } else {
                    w.main_window_title.as_str()
                })
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

pub fn close_application(name: &str) -> Result<String, String> {
    let windows = running_windows()?;
    let win = match_window(name, &windows)?;
    let hwnd = win.hwnd as *mut std::ffi::c_void;
    if unsafe { IsWindow(hwnd) } == 0 {
        return Err("That window is no longer open.".into());
    }
    let ok = unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
    if ok != 0 {
        Ok(format!(
            "Requested close for {} ({})",
            win.process_name, win.id
        ))
    } else {
        Err(format!("Windows declined to close {}.", win.process_name))
    }
}

pub fn resize_window(target: Option<&str>, action: &str) -> Result<String, String> {
    let (hwnd, label) = if let Some(name) = target.map(str::trim).filter(|s| !s.is_empty()) {
        let windows = running_windows()?;
        let win = match_window(name, &windows)?;
        (win.hwnd as *mut std::ffi::c_void, win.process_name.clone())
    } else {
        let fg = unsafe { GetForegroundWindow() };
        if fg.is_null() {
            return Err("No active window found.".into());
        }
        (fg, "active window".into())
    };
    if unsafe { IsWindow(hwnd) } == 0 {
        return Err("That window is no longer open.".into());
    }
    let normalized_action = action.trim().to_lowercase();
    if matches!(
        normalized_action.as_str(),
        "left" | "right" | "next-monitor" | "prev-monitor"
    ) || normalized_action.starts_with("monitor:")
    {
        return crate::win::snap_window(hwnd, &normalized_action);
    }
    match normalized_action.as_str() {
        "maximize" => {
            unsafe { ShowWindow(hwnd, SW_MAXIMIZE) };
            Ok(format!("Maximized {label}"))
        }
        "minimize" => {
            unsafe { ShowWindow(hwnd, SW_MINIMIZE) };
            Ok(format!("Minimized {label}"))
        }
        "restore" => {
            unsafe { ShowWindow(hwnd, SW_RESTORE) };
            Ok(format!("Restored {label}"))
        }
        dims => {
            let (w_str, h_str) = dims
                .split_once('x')
                .ok_or_else(|| format!("Unsupported resize action: {action}"))?;
            let width: i32 = w_str
                .trim()
                .parse()
                .map_err(|_| "Invalid window width.".to_string())?;
            let height: i32 = h_str
                .trim()
                .parse()
                .map_err(|_| "Invalid window height.".to_string())?;
            if !(200..=7680).contains(&width) || !(150..=4320).contains(&height) {
                return Err("Window size must be between 200x150 and 7680x4320.".into());
            }
            unsafe {
                ShowWindow(hwnd, SW_RESTORE);
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    width,
                    height,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            Ok(format!("Resized {label} to {width}x{height}"))
        }
    }
}

fn run_uia(mode: &str, target: &str, text: &str) -> Result<serde_json::Value, String> {
    run_uia_payload(mode, target, text, None)
}

fn run_uia_payload(
    mode: &str,
    target: &str,
    text: &str,
    payload: Option<&str>,
) -> Result<serde_json::Value, String> {
    let mut script = tempfile::Builder::new()
        .suffix(".ps1")
        .tempfile()
        .map_err(|e| e.to_string())?;
    std::io::Write::write_all(&mut script, include_str!("uia.ps1").as_bytes())
        .map_err(|e| e.to_string())?;
    let pid = std::process::id().to_string();
    let mut command = Command::new("powershell.exe");
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(script.path())
        .args([
            "-Mode",
            mode,
            "-TargetName",
            target,
            "-InputText",
            text,
            "-SkipPid",
            &pid,
        ]);
    if let Some(payload) = payload {
        command.args(["-PayloadJson", payload]);
    }
    let out = command
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "UI Automation failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let line = raw
        .lines()
        .rev()
        .find(|l| l.trim().starts_with('{'))
        .ok_or_else(|| "UI Automation returned no result.".to_string())?;
    serde_json::from_str(line).map_err(|e| e.to_string())
}

fn mouse_click(x: i32, y: i32) -> Result<(), String> {
    unsafe {
        if SetCursorPos(x, y) == 0 {
            return Err("Could not move the pointer to the target.".into());
        }
    }
    std::thread::sleep(Duration::from_millis(40));
    let send = |flags: u32| -> bool {
        let input = INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        unsafe { SendInput(1, &input, std::mem::size_of::<INPUT>() as i32) == 1 }
    };
    if !send(MOUSEEVENTF_LEFTDOWN) {
        return Err("Windows did not accept the mouse click.".into());
    }
    std::thread::sleep(Duration::from_millis(40));
    if !send(MOUSEEVENTF_LEFTUP) {
        return Err("Windows did not accept the mouse release.".into());
    }
    Ok(())
}

/// Reads the screen with OCR (and, for color words, a solid-color region finder)
/// and clicks the best matching label or region with the mouse.
fn screen_click_fallback(name: &str) -> Result<String, String> {
    let color = crate::screen::color_word(name);
    let scan = crate::screen::scan_screen(color)?;
    let mut target = crate::screen::best_text_target(&scan.words, name);
    if target.is_none() {
        if color.is_some() {
            let stripped = crate::screen::without_color_words(name);
            if !stripped.trim().is_empty() {
                target = crate::screen::best_text_target(&scan.words, &stripped);
            }
        }
    }
    if target.is_none() {
        if let Some(blob) = scan.blob.clone() {
            target = Some(crate::screen::blob_target(blob));
        }
    }
    let target = target.ok_or_else(|| {
        "no matching visible label or colored button was found on screen".to_string()
    })?;
    mouse_click(target.x, target.y)?;
    if target.color {
        Ok(format!(
            "Clicked the {} button on screen.",
            target.label
        ))
    } else {
        Ok(format!("Clicked “{}” on screen.", target.label))
    }
}

/// For a messy spoken request such as "like in the ninth question click on C",
/// returns the target after the last click/tap/hit/press verb ("C"). Returns
/// None when there is no such embedded clause or it would repeat the name.
fn last_click_clause(name: &str) -> Option<String> {
    let mut words = Vec::new();
    let mut start = None;
    for (i, ch) in name.char_indices() {
        if ch.is_whitespace() {
            if let Some(s) = start.take() {
                words.push((s, i));
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        words.push((s, name.len()));
    }
    let mut clause = None;
    for (index, (s, e)) in words.iter().enumerate() {
        let token = name[*s..*e]
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_ascii_lowercase();
        if index == 0 || !matches!(token.as_str(), "click" | "tap" | "hit" | "press") {
            continue;
        }
        let mut after = name[*e..].trim();
        for prefix in ["on ", "at "] {
            if after
                .get(..prefix.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
            {
                after = after[prefix.len()..].trim();
            }
        }
        if after
            .get(..4)
            .is_some_and(|p| p.eq_ignore_ascii_case("the "))
        {
            after = after[4..].trim();
        }
        let after = after.trim_end_matches(['.', ',', '?', '!']).trim();
        let button_suffix = after.len().checked_sub(7).filter(|start| {
            *start > 0 && after.is_char_boundary(*start)
        });
        let after = match button_suffix {
            Some(start) if after[start..].eq_ignore_ascii_case(" button") => after[..start].trim(),
            _ => after,
        };
        if !after.is_empty() && !after.eq_ignore_ascii_case(name) {
            clause = Some(after.to_owned());
        }
    }
    clause
}

/// True for positional click targets such as "first video" produced by
/// "play the first video" or "click the first result".
fn is_first_video_query(name: &str) -> bool {
    matches!(
        norm(name).as_str(),
        "first video"
            | "the first video"
            | "top video"
            | "the top video"
            | "first result"
            | "the first result"
            | "top result"
            | "the top result"
            | "first one"
            | "the first one"
            | "video one"
            | "number one video"
            | "first video result"
            | "first video link"
    )
}

/// Clicks the first video entry on the page already open in the browser.
/// Retries briefly because a page opened by an earlier command in a chain may
/// still be loading.
fn click_first_video() -> Result<String, String> {
    let mut last = "No video found on the open page.".to_owned();
    for attempt in 0..6 {
        match run_uia("first_video", "", "") {
            Ok(v) => {
                let msg = v
                    .get("message")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("Done")
                    .to_owned();
                if v.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
                    return Ok(msg);
                }
                last = msg;
            }
            Err(e) => last = e,
        }
        if attempt < 5 {
            std::thread::sleep(Duration::from_millis(600));
        }
    }
    Err(format!("Could not play the first video: {last}"))
}

pub fn click_element(name: &str) -> Result<String, String> {
    if is_first_video_query(name) {
        return click_first_video();
    }
    let primary = click_element_once(name);
    if primary.is_ok() {
        return primary;
    }
    if let Some(clause) = last_click_clause(name) {
        if let Ok(msg) = click_element_once(&clause) {
            return Ok(msg);
        }
    }
    primary
}

fn click_element_once(name: &str) -> Result<String, String> {
    let uia = run_uia("click", name, "").and_then(|v| {
        let msg = v
            .get("message")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Done")
            .to_owned();
        if v.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
            Ok(msg)
        } else {
            Err(msg)
        }
    });
    match uia {
        Ok(msg) => Ok(msg),
        Err(uia_err) => match screen_click_fallback(name) {
            Ok(msg) => Ok(msg),
            Err(screen_err) => Err(format!("{uia_err} Screen fallback: {screen_err}.")),
        },
    }
}

pub fn type_in_element(target: Option<&str>, text: &str) -> Result<String, String> {
    let v = run_uia("type", target.unwrap_or(""), text)?;
    let msg = v
        .get("message")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Done")
        .to_owned();
    if v.get("ok").and_then(serde_json::Value::as_bool) == Some(true) {
        Ok(msg)
    } else {
        Err(msg)
    }
}

pub fn list_ui_elements() -> Result<String, String> {
    let v = run_uia("list", "", "")?;
    if v.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
        return Err(v
            .get("message")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Could not inspect active window.")
            .to_owned());
    }
    let window = v
        .get("window")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Active window");
    let elements = v
        .get("elements")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    if elements.is_empty() {
        return Ok(format!("No interactive elements found in {window}."));
    }
    let mut lines = vec![format!("Window: {window}")];
    for el in elements {
        let role = el
            .get("role")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Control");
        let name = el
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        lines.push(format!("- [{role}] {name}"));
    }
    Ok(lines.join("\n"))
}

pub fn search_project(root: &Path, query: &str) -> Result<Vec<String>, String> {
    if !root.is_dir() {
        return Err("Choose a project folder in Workspace first.".into());
    }
    let query = query.to_lowercase();
    let mut stack = vec![root.to_path_buf()];
    let mut found = vec![];
    let mut visited = 0;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visited += 1;
            if visited > 5000 {
                return Ok(found);
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_string();
            if kind.is_dir()
                && !matches!(name.as_str(), ".git" | "target" | "node_modules" | ".venv")
            {
                stack.push(entry.path());
            } else if kind.is_file() && name.to_lowercase().contains(&query) {
                found.push(entry.path().display().to_string());
                if found.len() >= 100 {
                    return Ok(found);
                }
            }
        }
    }
    Ok(found)
}


/// Brings an already open application window to the foreground.
pub fn focus_window(name: &str) -> Result<String, String> {
    let windows = running_windows()?;
    let win = match_window(name, &windows)?;
    let hwnd = win.hwnd as *mut std::ffi::c_void;
    if unsafe { IsWindow(hwnd) } == 0 {
        return Err("That window is no longer open.".into());
    }
    crate::win::bring_to_front(hwnd);
    let label = if win.main_window_title.trim().is_empty() {
        win.process_name.clone()
    } else {
        win.main_window_title.clone()
    };
    Ok(format!("Switched to {label}"))
}

pub fn volume(action: &str) -> Result<String, String> {
    crate::system::volume_key(action)
}

pub fn media(action: &str) -> Result<String, String> {
    crate::system::media_key(action)
}

pub fn lock_pc() -> Result<String, String> {
    crate::system::lock_workstation()
}

pub fn copy_selection() -> Result<String, String> {
    crate::system::copy_selection()
}

pub fn paste_clipboard() -> Result<String, String> {
    crate::system::paste_clipboard()
}

pub fn type_unicode(text: &str) -> Result<String, String> {
    crate::system::type_unicode(text)
}

/// Music service used when the user asks to play a specific song or artist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicService {
    YouTube,
    YouTubeMusic,
    Spotify,
    AppleMusic,
}
impl MusicService {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_lowercase().as_str() {
            "youtube_music" | "youtube music" => Self::YouTubeMusic,
            "spotify" => Self::Spotify,
            "apple_music" | "apple music" => Self::AppleMusic,
            _ => Self::YouTube,
        }
    }
}

/// Percent-encodes a query for a URL, keeping ASCII letters, digits, `-_.~`.
fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Asks YouTube for the top video result for a query and returns its 11-character id.
fn youtube_first_video(query: &str) -> Option<String> {
    let script = r#"$ProgressPreference = 'SilentlyContinue'
try {
  $q = [uri]::EscapeDataString($env:ND_QUERY)
  $r = Invoke-WebRequest -UseBasicParsing -Uri "https://www.youtube.com/results?search_query=$q" -TimeoutSec 8 -Headers @{ 'Accept-Language' = 'en-US,en;q=0.9' } -UserAgent 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36'
  $m = [regex]::Match($r.Content, '"videoRenderer":\{"videoId":"([A-Za-z0-9_-]{11})"')
  if ($m.Success) { $m.Groups[1].Value }
} catch { }
"#;
    let out = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .env("ND_QUERY", query)
        .creation_flags(0x08000000)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let id = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (id.len() == 11
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')))
    .then_some(id)
}

/// Plays a song or artist on the chosen music service in the default browser.
/// YouTube tries to open the top video result directly and falls back to search.
pub fn play_music(query: &str, service: MusicService) -> Result<String, String> {
    let query = query.trim().trim_end_matches(['.', ',', '?', '!']).trim();
    if query.is_empty() {
        return Err("Say the song or artist to play.".into());
    }
    let encoded = percent_encode(query);
    let (url, label) = match service {
        MusicService::YouTube => match youtube_first_video(query) {
            Some(id) => (format!("https://www.youtube.com/watch?v={id}"), "YouTube"),
            None => (
                format!("https://www.youtube.com/results?search_query={encoded}"),
                "YouTube",
            ),
        },
        MusicService::YouTubeMusic => (
            format!("https://music.youtube.com/search?q={encoded}"),
            "YouTube Music",
        ),
        MusicService::Spotify => (
            format!("https://open.spotify.com/search/{encoded}"),
            "Spotify",
        ),
        MusicService::AppleMusic => (
            format!("https://music.apple.com/us/search?term={encoded}"),
            "Apple Music",
        ),
    };
    open(std::ffi::OsStr::new(&url))?;
    Ok(format!("Playing “{query}” on {label}"))
}

/// Fills the active window's matching form fields from the personal profile.
/// Existing text is kept unless `overwrite` is true.
pub fn fill_form(profile: &Profile, overwrite: bool) -> Result<String, String> {
    if profile.is_empty() {
        return Err(
            "The personal profile is empty. Say “remember my email is …” or add details in the Memory tab first."
                .into(),
        );
    }
    let listing = run_uia("form_fields", "", "")?;
    if listing.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
        return Err(listing
            .get("message")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Could not read the form fields.")
            .to_owned());
    }
    let window = listing
        .get("window")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Active window")
        .to_owned();
    let fields: Vec<FormField> = listing
        .get("fields")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    if fields.is_empty() {
        return Err(format!("No fillable text fields found in {window}."));
    }
    let plan = profile.plan_fill(&fields, overwrite);
    if plan.assignments.is_empty() {
        if !plan.skipped.is_empty() {
            return Err(format!(
                "Matching fields already contain text in {window}. Say “fill the form overwrite” to replace it."
            ));
        }
        return Err(format!(
            "No form fields in {window} matched the personal profile."
        ));
    }
    let payload: Vec<serde_json::Value> = plan
        .assignments
        .iter()
        .map(|(index, value, _)| serde_json::json!({ "index": index, "value": value }))
        .collect();
    let payload = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    let result = run_uia_payload("fill", "", "", Some(&payload))?;
    if result.get("ok").and_then(serde_json::Value::as_bool) != Some(true) {
        return Err(result
            .get("message")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Could not fill the form.")
            .to_owned());
    }
    let labels: Vec<String> = plan
        .assignments
        .iter()
        .map(|(_, _, label)| label.clone())
        .collect();
    let mut message = format!(
        "Filled {} field{} in {window}: {}",
        plan.assignments.len(),
        if plan.assignments.len() == 1 { "" } else { "s" },
        labels.join(", ")
    );
    if !plan.skipped.is_empty() {
        message.push_str(&format!(" · kept existing: {}", plan.skipped.join(", ")));
    }
    let failed: Vec<String> = result
        .get("failed")
        .and_then(serde_json::Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    if !failed.is_empty() {
        message.push_str(&format!(" · could not fill: {}", failed.join(", ")));
    }
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encodes_music_queries_and_parses_services() {
        assert_eq!(percent_encode("Shape of You"), "Shape%20of%20You");
        assert_eq!(percent_encode("caf\u{e9} & tea"), "caf%C3%A9%20%26%20tea");
        assert_eq!(percent_encode("a-b_c.d~"), "a-b_c.d~");
        assert_eq!(MusicService::parse("spotify"), MusicService::Spotify);
        assert_eq!(MusicService::parse("youtube_music"), MusicService::YouTubeMusic);
        assert_eq!(MusicService::parse("apple_music"), MusicService::AppleMusic);
        assert_eq!(MusicService::parse("unknown"), MusicService::YouTube);
    }
    #[test]
    fn extracts_last_click_clause_from_messy_requests() {
        assert_eq!(
            last_click_clause("like in the ninth question click on C").as_deref(),
            Some("C")
        );
        assert_eq!(
            last_click_clause("the ninth question press the cancel button").as_deref(),
            Some("cancel")
        );
        assert_eq!(last_click_clause("click on C"), None);
        assert_eq!(last_click_clause("Click on C"), None);
        assert_eq!(last_click_clause("YouTube Brazilian"), None);
        assert_eq!(last_click_clause("red"), None);
        assert_eq!(last_click_clause("Cancel button"), None);
        assert_eq!(last_click_clause("Tap C."), None);
        assert_eq!(
            last_click_clause("the ninth question tap C.").as_deref(),
            Some("C")
        );
    }
    #[test]
    fn corrects_only_unique_close_names() {
        let names = vec!["Notepad".to_owned(), "Calculator".to_owned()];
        assert_eq!(voice_match("nopad", &names).as_deref(), Some("Notepad"));
        assert_eq!(voice_match("unrelated", &names), None);
        assert_eq!(
            voice_match("testa", &["testb".into(), "testc".into()]),
            None
        );
    }
    #[test]
    fn typed_typos_get_the_same_recovery_as_speech() {
        // Typed input runs through correct_voice_app too, so "Opne Notepad" behaves like the spoken form.
        assert_eq!(correct_voice_app("Opne Notepad"), "Open Notepad");
        assert_eq!(correct_voice_app("Open Notepad"), "Open Notepad");
    }

    #[test]
    fn recovers_misheard_command_verbs_and_app_names() {
        assert_eq!(canonical_command_verb("oppen"), Some("open"));
        assert_eq!(canonical_command_verb("opeen"), Some("open"));
        assert_eq!(canonical_command_verb("ope"), Some("open"));
        assert_eq!(canonical_command_verb("open"), Some("open"));
        assert_eq!(canonical_command_verb("cloes"), Some("close"));
        assert_eq!(canonical_command_verb("maximise"), Some("maximize"));
        assert_eq!(canonical_command_verb("notion"), None);
        assert_eq!(canonical_command_verb("the"), None);
        let names = vec![
            "Notion".to_owned(),
            "Notepad".to_owned(),
            "Calculator".to_owned(),
        ];
        assert_eq!(
            voice_open_fuzzy("oppen notion", &names).as_deref(),
            Some("Open Notion")
        );
        assert_eq!(
            voice_open_fuzzy("opeen notion", &names).as_deref(),
            Some("Open Notion")
        );
        assert_eq!(
            voice_open_fuzzy("oppen nosion please", &names).as_deref(),
            Some("Open Notion")
        );
        assert_eq!(voice_open_fuzzy("oppen something", &names), None);
        assert_eq!(voice_open_fuzzy("open notion", &names), None);
        assert!(similar_transcripts("oppen notion", "opeen notion"));
        assert!(similar_transcripts("oppen notion", "oppen notion"));
        assert!(!similar_transcripts("oppen notion", "play Shape of You"));
        assert!(!similar_transcripts("", "oppen notion"));
    }
    #[test]
    fn resolves_repeated_similar_transcripts_by_vote() {
        let names = vec![
            "Notion".to_owned(),
            "Notepad".to_owned(),
            "Calculator".to_owned(),
        ];
        let windows = vec![RunningWindow {
            id: 1,
            process_name: "notion".into(),
            main_window_title: "Notes - Notion".into(),
            hwnd: 100,
        }];
        assert_eq!(
            resolve_similar_commands_with(
                &["ope noshen".into(), "oppen noshin".into()],
                &names,
                &windows,
            )
            .as_deref(),
            Some("Open Notion")
        );
        assert_eq!(
            resolve_similar_commands_with(&["ope noshen".into()], &names, &windows),
            None
        );
        assert_eq!(
            resolve_similar_commands_with(
                &["oppen notion".into(), "open notepad".into()],
                &names,
                &windows,
            ),
            None
        );
    }
    #[test]
    fn recognizes_positional_first_video_queries() {
        assert!(is_first_video_query("first video"));
        assert!(is_first_video_query("The first video"));
        assert!(is_first_video_query("top result"));
        assert!(is_first_video_query("first result"));
        assert!(!is_first_video_query("Shape of You"));
        assert!(!is_first_video_query("first video games"));
        assert!(!is_first_video_query("first"));
    }
    #[test]
    fn browser_aliases_require_an_installed_browser() {
        let names = vec!["Brave".into(), "Google Chrome".into(), "Microsoft Edge".into()];
        assert_eq!(voice_match("breathe browser", &names).as_deref(), Some("Brave"));
        assert_eq!(voice_match("breath browser", &names).as_deref(), Some("Brave"));
        assert_eq!(voice_match("breath", &names).as_deref(), Some("Brave"));
        assert_eq!(voice_match("Brave browser", &names).as_deref(), Some("Brave"));
        assert_eq!(voice_match("chrome browser", &names).as_deref(), Some("Google Chrome"));
        assert_eq!(voice_match("breathe browser", &names[1..]), None);
        assert_eq!(voice_match("browser", &names), None);
    }
    #[test]
    fn matches_running_windows_and_protects_system_processes() {
        let windows = vec![
            RunningWindow {
                id: 1,
                process_name: "notepad".into(),
                main_window_title: "notes.txt - Notepad".into(),
                hwnd: 100,
            },
            RunningWindow {
                id: 2,
                process_name: "brave".into(),
                main_window_title: "New Tab - Brave".into(),
                hwnd: 200,
            },
            RunningWindow {
                id: 3,
                process_name: "explorer".into(),
                main_window_title: "Program Manager".into(),
                hwnd: 300,
            },
        ];
        assert_eq!(match_window("Notepad", &windows).unwrap().hwnd, 100);
        assert_eq!(match_window("breath browser", &windows).unwrap().hwnd, 200);
        assert!(match_window("explorer", &windows).is_err());
        assert!(match_window("unknown", &windows).is_err());
    }
    #[test]
    fn corrects_misheard_close_against_open_windows() {
        let windows = vec![RunningWindow {
            id: 1,
            process_name: "brave".into(),
            main_window_title: "Facebook - Brave".into(),
            hwnd: 100,
        }];
        assert_eq!(
            correct_voice_close_with("close book", &windows).as_deref(),
            Some("Close Facebook")
        );
        assert_eq!(
            correct_voice_close_with("cloud's book", &windows).as_deref(),
            Some("Close Facebook")
        );
        let ambiguous = vec![
            RunningWindow {
                id: 1,
                process_name: "brave".into(),
                main_window_title: "Facebook - Brave".into(),
                hwnd: 100,
            },
            RunningWindow {
                id: 2,
                process_name: "notepad".into(),
                main_window_title: "Notebook - Notepad".into(),
                hwnd: 200,
            },
        ];
        assert_eq!(correct_voice_close_with("close book", &ambiguous), None);
        assert_eq!(correct_voice_close_with("close xyzzy", &windows), None);
    }
}
