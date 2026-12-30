//! Windows system integration for desktop-wide features: single instance,
//! global push-to-talk hotkey, start with Windows, sounds/toasts, volume and
//! media keys, clipboard, Unicode typing, locking and update checks.

use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Shutdown::LockWorkStation;
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, RegisterHotKey, SendInput, UnregisterHotKey, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, VK_CONTROL,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMessageW, PostThreadMessageW, MSG, WM_APP, WM_HOTKEY,
};

const CREATE_NO_WINDOW: u32 = 0x08000000;
#[allow(dead_code)]
const CF_UNICODETEXT: u32 = 13;
const HOTKEY_ID: i32 = 1;
const WM_RELOAD_HOTKEY: u32 = WM_APP + 1;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Creates a named mutex so only one NeedleDive instance runs. Returns false when
/// another instance already holds it; the mutex handle is kept for the process lifetime.
pub fn ensure_single_instance() -> bool {
    static HANDLE_STORE: OnceLock<usize> = OnceLock::new();
    let name = wide("Local\\NeedleDiveSingleton");
    let handle = unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };
    if handle.is_null() {
        return true;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(handle) };
        return false;
    }
    let _ = HANDLE_STORE.set(handle as usize);
    true
}

/// Parses a hotkey such as "Ctrl+Alt+Space", "Ctrl+Shift+F9" or "F10".
pub fn parse_hotkey(spec: &str) -> Option<(u32, u32)> {
    let mut mods = MOD_NOREPEAT;
    let mut vk = None;
    let mut any_modifier = false;
    for part in spec.split('+').map(|p| p.trim().to_lowercase()) {
        if part.is_empty() {
            continue;
        }
        match part.as_str() {
            "ctrl" | "control" => {
                mods |= MOD_CONTROL;
                any_modifier = true;
            }
            "alt" => {
                mods |= MOD_ALT;
                any_modifier = true;
            }
            "shift" => {
                mods |= MOD_SHIFT;
                any_modifier = true;
            }
            "space" => vk = Some(0x20),
            "capslock" => vk = Some(0x14),
            other => {
                if let Some(n) = other
                    .strip_prefix('f')
                    .and_then(|n| n.parse::<u32>().ok())
                    .filter(|n| (1..=12).contains(n))
                {
                    vk = Some(0x6F + n);
                } else if other.len() == 1 {
                    let c = other.chars().next()?.to_ascii_uppercase();
                    if c.is_ascii_uppercase() || c.is_ascii_digit() {
                        vk = Some(c as u32);
                    } else {
                        return None;
                    }
                } else {
                    return None;
                }
            }
        }
    }
    let vk = vk?;
    if !any_modifier && vk >= 0x70 && vk <= 0x7B {
        // Bare function keys are fine with MOD_NOREPEAT only.
    }
    Some((mods, vk))
}

pub struct Hotkey {
    thread_id: u32,
    current: Arc<Mutex<Option<(u32, u32)>>>,
}

impl Hotkey {
    /// Changes the active hotkey without restarting the app.
    pub fn set(&self, spec: &str) -> bool {
        let parsed = parse_hotkey(spec);
        if let Ok(mut slot) = self.current.lock() {
            *slot = parsed;
        }
        let posted =
            unsafe { PostThreadMessageW(self.thread_id, WM_RELOAD_HOTKEY, 0, 0) } != 0;
        posted && parsed.is_some()
    }
}

/// Starts a background message-loop thread that fires `on_press` for the global hotkey.
pub fn spawn_hotkey<F: Fn() + Send + 'static>(spec: &str, on_press: F) -> Hotkey {
    let current = Arc::new(Mutex::new(parse_hotkey(spec)));
    let thread_slot = current.clone();
    let (ready_tx, ready_rx) = mpsc::channel::<(u32, bool)>();
    std::thread::Builder::new()
        .name("needledive-hotkey".into())
        .spawn(move || unsafe {
            let tid = GetCurrentThreadId();
            // Create the thread message queue before any PostThreadMessageW can target it.
            let mut msg: MSG = std::mem::zeroed();
            windows_sys::Win32::UI::WindowsAndMessaging::PeekMessageW(
                &mut msg,
                std::ptr::null_mut(),
                0,
                0,
                0,
            );
            let mut registered = false;
            if let Some((mods, vk)) = *thread_slot.lock().unwrap_or_else(|e| e.into_inner()) {
                registered = RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, mods, vk) != 0;
            }
            let _ = ready_tx.send((tid, registered));
            loop {
                let result = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
                if result <= 0 {
                    break;
                }
                if msg.message == WM_HOTKEY {
                    on_press();
                } else if msg.message == WM_RELOAD_HOTKEY {
                    UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
                    if let Some((mods, vk)) =
                        *thread_slot.lock().unwrap_or_else(|e| e.into_inner())
                    {
                        RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, mods, vk);
                    }
                }
            }
        })
        .ok();
    let (thread_id, _registered) = ready_rx
        .recv_timeout(Duration::from_millis(1500))
        .unwrap_or((0, false));
    Hotkey { thread_id, current }
}

/// Adds or removes NeedleDive from the current user's Windows Run key.
pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let value = format!("\"{}\"", exe.display());
    let key = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    let status = if enabled {
        Command::new("reg.exe")
            .args([
                "add", key, "/v", "NeedleDive", "/t", "REG_SZ", "/d", &value, "/f",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    } else {
        Command::new("reg.exe")
            .args(["delete", key, "/v", "NeedleDive", "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    }
    .map_err(|e| e.to_string())?;
    if status.status.success() || !enabled {
        Ok(())
    } else {
        Err(format!(
            "Could not update the Windows startup entry: {}",
            String::from_utf8_lossy(&status.stderr).trim()
        ))
    }
}

pub fn beep(kind: Beep) {
    let style = match kind {
        Beep::Start => 0x40,
        Beep::Done => 0x00,
        Beep::Confirm => 0x30,
        Beep::Error => 0x10,
    };
    unsafe { MessageBeep(style) };
}

#[derive(Clone, Copy)]
pub enum Beep {
    Start,
    Done,
    Confirm,
    Error,
}

/// Shows a tray balloon notification through a short-lived hidden PowerShell process.
pub fn toast(title: &str, body: &str) {
    let clean = |s: &str| -> String {
        s.chars()
            .filter(|c| !c.is_control())
            .take(240)
            .collect::<String>()
            .replace('\'', "''")
    };
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; $n = New-Object System.Windows.Forms.NotifyIcon; $n.Icon = [System.Drawing.SystemIcons]::Information; $n.BalloonTipTitle = '{}'; $n.BalloonTipText = '{}'; $n.Visible = $true; $n.ShowBalloonTip(6000); Start-Sleep -Seconds 7; $n.Dispose()",
        clean(title),
        clean(body)
    );
    let _ = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

pub fn lock_workstation() -> Result<String, String> {
    if unsafe { LockWorkStation() } != 0 {
        Ok("Locked Windows".into())
    } else {
        Err("Windows declined to lock the workstation.".into())
    }
}

pub fn volume_key(action: &str) -> Result<String, String> {
    let (vk, label) = match action {
        "up" => (0xAFu16, "Volume up"),
        "down" => (0xAEu16, "Volume down"),
        "mute" => (0xADu16, "Muted volume"),
        _ => return Err(format!("Unsupported volume action: {action}")),
    };
    send_vk(vk);
    Ok(label.into())
}

pub fn media_key(action: &str) -> Result<String, String> {
    let (vk, label) = match action {
        "play_pause" => (0xB3u16, "Played/paused media"),
        "next" => (0xB0u16, "Skipped to next track"),
        "previous" => (0xB1u16, "Went to previous track"),
        "stop" => (0xB2u16, "Stopped media"),
        _ => return Err(format!("Unsupported media action: {action}")),
    };
    send_vk(vk);
    Ok(label.into())
}

fn send_vk(vk: u16) {
    unsafe {
        keybd_event(vk as u8, 0, 0, 0);
        keybd_event(vk as u8, 0, KEYEVENTF_KEYUP, 0);
    }
}

/// Sends a keyboard shortcut such as Ctrl+C or Ctrl+V to the focused window.
pub fn key_combo(mods: &[u16], key: u16) -> Result<(), String> {
    let mut taps = Vec::new();
    for m in mods {
        taps.push((*m, false));
    }
    taps.push((key, false));
    taps.push((key, true));
    for m in mods.iter().rev() {
        taps.push((*m, true));
    }
    for (vk, up) in taps {
        unsafe {
            keybd_event(
                vk as u8,
                0,
                if up { KEYEVENTF_KEYUP } else { 0 },
                0,
            );
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    Ok(())
}

const VK_SHIFT_KEY: u16 = 0x10;
const VK_CTRL_KEY: u16 = 0x11;
const VK_ALT_KEY: u16 = 0x12;
const VK_WIN_KEY: u16 = 0x5B;

fn modifier_vk(token: &str) -> Option<(u16, &'static str)> {
    match token {
        "ctrl" | "control" => Some((VK_CTRL_KEY, "ctrl")),
        "shift" => Some((VK_SHIFT_KEY, "shift")),
        "alt" | "option" => Some((VK_ALT_KEY, "alt")),
        "win" | "windows" | "super" | "cmd" | "command" | "meta" => Some((VK_WIN_KEY, "win")),
        _ => None,
    }
}

/// Maps a single key name (speech or typed) to its virtual-key code and canonical name.
fn key_lookup(token: &str) -> Option<(u16, String)> {
    let named: Option<(u16, &str)> = match token {
        "enter" | "return" => Some((0x0D, "enter")),
        "esc" | "escape" => Some((0x1B, "esc")),
        "tab" => Some((0x09, "tab")),
        "space" | "spacebar" => Some((0x20, "space")),
        "backspace" => Some((0x08, "backspace")),
        "delete" | "del" => Some((0x2E, "delete")),
        "insert" | "ins" => Some((0x2D, "insert")),
        "home" => Some((0x24, "home")),
        "end" => Some((0x23, "end")),
        "pageup" => Some((0x21, "pageup")),
        "pagedown" => Some((0x22, "pagedown")),
        "up" => Some((0x26, "up")),
        "down" => Some((0x28, "down")),
        "left" => Some((0x25, "left")),
        "right" => Some((0x27, "right")),
        "plus" | "add" => Some((0xBB, "plus")),
        "equal" | "equals" => Some((0xBB, "equal")),
        "minus" | "dash" | "hyphen" | "subtract" => Some((0xBD, "minus")),
        "comma" => Some((0xBC, "comma")),
        "period" | "dot" | "fullstop" => Some((0xBE, "period")),
        "slash" | "forwardslash" => Some((0xBF, "slash")),
        "backslash" => Some((0xDC, "backslash")),
        "semicolon" => Some((0xBA, "semicolon")),
        "quote" | "apostrophe" => Some((0xDE, "quote")),
        "backtick" | "grave" => Some((0xC0, "backtick")),
        "bracketleft" | "leftbracket" => Some((0xDB, "bracketleft")),
        "bracketright" | "rightbracket" => Some((0xDD, "bracketright")),
        "capslock" => Some((0x14, "capslock")),
        _ => None,
    };
    if let Some((vk, name)) = named {
        return Some((vk, name.to_owned()));
    }
    if let Some(n) = token
        .strip_prefix('f')
        .and_then(|n| n.parse::<u32>().ok())
        .filter(|n| (1..=24).contains(n))
    {
        return Some((0x6F + n as u16, format!("f{n}")));
    }
    let mut chars = token.chars();
    let first = chars.next()?;
    if chars.next().is_none() && first.is_ascii_alphanumeric() {
        return Some((
            first.to_ascii_uppercase() as u16,
            first.to_ascii_lowercase().to_string(),
        ));
    }
    None
}

fn raw_key_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in text.split_whitespace() {
        let cleaned = raw.trim_matches(|c: char| !c.is_alphanumeric() && c != '+');
        if cleaned.is_empty() {
            continue;
        }
        if cleaned == "+" {
            out.push("plus".into());
        } else if cleaned.contains('+') {
            for part in cleaned.split('+').filter(|p| !p.is_empty()) {
                out.push(part.to_ascii_lowercase());
            }
        } else {
            out.push(cleaned.to_ascii_lowercase());
        }
    }
    out
}

fn collapse_key_tokens(tokens: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if i + 1 < tokens.len() {
            let combined = match (tokens[i].as_str(), tokens[i + 1].as_str()) {
                ("page", "up") => Some("pageup"),
                ("page", "down") => Some("pagedown"),
                ("up", "arrow") | ("arrow", "up") => Some("up"),
                ("down", "arrow") | ("arrow", "down") => Some("down"),
                ("left", "arrow") | ("arrow", "left") => Some("left"),
                ("right", "arrow") | ("arrow", "right") => Some("right"),
                ("space", "bar") => Some("space"),
                ("back", "space") => Some("backspace"),
                ("caps", "lock") => Some("capslock"),
                ("left", "bracket") => Some("bracketleft"),
                ("right", "bracket") => Some("bracketright"),
                _ => None,
            };
            if let Some(joined) = combined {
                out.push(joined.to_owned());
                i += 2;
                continue;
            }
        }
        out.push(tokens[i].clone());
        i += 1;
    }
    out
}

/// Resolves modifier and key tokens into (modifier VKs, key VK, canonical spec).
/// A `plus` token followed by another key acts as speech glue ("ctrl plus t").
fn resolve_key_tokens(tokens: &[String]) -> Option<(Vec<u16>, u16, String)> {
    let mut mods: Vec<(u16, &'static str)> = Vec::new();
    let mut key: Option<(u16, String)> = None;
    for (i, token) in tokens.iter().enumerate() {
        if token == "plus" && i + 1 < tokens.len() {
            continue;
        }
        if let Some((vk, name)) = modifier_vk(token) {
            if !mods.iter().any(|(_, existing)| *existing == name) {
                mods.push((vk, name));
            }
            continue;
        }
        if let Some((vk, name)) = key_lookup(token) {
            if key.is_some() {
                return None;
            }
            key = Some((vk, name));
            continue;
        }
        return None;
    }
    let (vk, name) = key?;
    let order = ["ctrl", "shift", "alt", "win"];
    mods.sort_by_key(|(_, name)| order.iter().position(|x| x == name).unwrap_or(99));
    let mut parts: Vec<String> = mods.iter().map(|(_, name)| (*name).to_owned()).collect();
    parts.push(name);
    Some((
        mods.iter().map(|(vk, _)| *vk).collect(),
        vk,
        parts.join("+"),
    ))
}

/// Parses a spoken or typed key request such as "click enter", "click A",
/// "press ctrl shift plus t" or "press ctrl+shift+t" into a canonical spec.
/// Requests that name a button ("click the red button") are not key presses.
pub fn parse_key_speech(request: &str) -> Option<String> {
    let mut tokens = raw_key_tokens(request);
    if tokens
        .iter()
        .any(|t| matches!(t.as_str(), "button" | "buttons"))
    {
        return None;
    }
    let noise = [
        "the", "key", "keys", "combination", "combo", "shortcut", "shortcuts", "please",
    ];
    tokens.retain(|t| !noise.contains(&t.as_str()));
    while let Some(first) = tokens.first() {
        if matches!(
            first.as_str(),
            "click" | "press" | "hit" | "tap" | "push" | "stroke" | "strike" | "on" | "in"
        ) {
            tokens.remove(0);
        } else {
            break;
        }
    }
    if tokens.is_empty() {
        return None;
    }
    let collapsed = collapse_key_tokens(tokens);
    resolve_key_tokens(&collapsed).map(|(_, _, canonical)| canonical)
}

fn key_display_token(token: &str) -> String {
    match token {
        "ctrl" => "Ctrl".into(),
        "shift" => "Shift".into(),
        "alt" => "Alt".into(),
        "win" => "Win".into(),
        "enter" => "Enter".into(),
        "esc" => "Esc".into(),
        "tab" => "Tab".into(),
        "space" => "Space".into(),
        "backspace" => "Backspace".into(),
        "delete" => "Delete".into(),
        "insert" => "Insert".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "pageup" => "Page Up".into(),
        "pagedown" => "Page Down".into(),
        "up" => "Up Arrow".into(),
        "down" => "Down Arrow".into(),
        "left" => "Left Arrow".into(),
        "right" => "Right Arrow".into(),
        "plus" => "Plus".into(),
        "equal" => "Equals".into(),
        "minus" => "Minus".into(),
        "comma" => "Comma".into(),
        "period" => "Period".into(),
        "slash" => "Slash".into(),
        "backslash" => "Backslash".into(),
        "semicolon" => "Semicolon".into(),
        "quote" => "Quote".into(),
        "backtick" => "Backtick".into(),
        "bracketleft" => "Left Bracket".into(),
        "bracketright" => "Right Bracket".into(),
        "capslock" => "Caps Lock".into(),
        other => other.to_ascii_uppercase(),
    }
}

/// Human-readable label for a canonical key spec ("ctrl+shift+t" -> "Ctrl+Shift+T").
pub fn key_display(spec: &str) -> String {
    spec.split('+')
        .filter(|p| !p.is_empty())
        .map(key_display_token)
        .collect::<Vec<_>>()
        .join("+")
}

/// Presses a key or key combination in the focused window.
pub fn press_keys(spec: &str) -> Result<String, String> {
    let tokens = collapse_key_tokens(raw_key_tokens(spec));
    let (mods, vk, canonical) = resolve_key_tokens(&tokens)
        .ok_or_else(|| format!("Unknown key or key combination: {spec}"))?;
    key_combo(&mods, vk)?;
    Ok(format!("Pressed {}", key_display(&canonical)))
}

pub fn copy_selection() -> Result<String, String> {
    key_combo(&[VK_CONTROL], 0x43)?;
    Ok("Copied the selection to the clipboard".into())
}

pub fn paste_clipboard() -> Result<String, String> {
    key_combo(&[VK_CONTROL], 0x56)?;
    Ok("Pasted the clipboard".into())
}

/// Types text as Unicode keystrokes into the focused window (used for dictation).
pub fn type_unicode(text: &str) -> Result<String, String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    if units.is_empty() {
        return Ok("Nothing to type".into());
    }
    for unit in units {
        send_key_input(&KEYBDINPUT {
            wVk: 0,
            wScan: unit,
            dwFlags: KEYEVENTF_UNICODE,
            time: 0,
            dwExtraInfo: 0,
        });
        send_key_input(&KEYBDINPUT {
            wVk: 0,
            wScan: unit,
            dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
            time: 0,
            dwExtraInfo: 0,
        });
    }
    Ok(format!("Typed {} characters", text.chars().count()))
}

fn send_key_input(ki: &KEYBDINPUT) {
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: *ki },
    };
    unsafe {
        SendInput(1, &input, std::mem::size_of::<INPUT>() as i32);
    }
}

#[allow(dead_code)]
pub fn clipboard_get() -> Result<String, String> {
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Err("Could not open the clipboard.".into());
        }
        let handle = GetClipboardData(CF_UNICODETEXT);
        if handle.is_null() {
            CloseClipboard();
            return Err("The clipboard does not contain text.".into());
        }
        let ptr = GlobalLock(handle) as *const u16;
        if ptr.is_null() {
            CloseClipboard();
            return Err("Could not read the clipboard.".into());
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
        GlobalUnlock(handle);
        CloseClipboard();
        Ok(text)
    }
}

#[allow(dead_code)]
pub fn clipboard_set(text: &str) -> Result<String, String> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if mem.is_null() {
            return Err("Could not allocate clipboard memory.".into());
        }
        let ptr = GlobalLock(mem) as *mut u16;
        if ptr.is_null() {
            return Err("Could not lock clipboard memory.".into());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(mem);
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Err("Could not open the clipboard.".into());
        }
        EmptyClipboard();
        let result = SetClipboardData(CF_UNICODETEXT, mem);
        CloseClipboard();
        if result.is_null() {
            Err("Windows refused to set the clipboard.".into())
        } else {
            Ok("Copied to clipboard".into())
        }
    }
}

const REPO_LATEST: &str = "https://api.github.com/repos/SK-R-E-Z-A/needledive/releases/latest";

/// Checks GitHub Releases for a newer version. Returns the newer tag when available.
pub fn check_update() -> Result<Option<String>, String> {
    let script = format!(
        "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; $r = Invoke-RestMethod -Uri '{}' -Headers @{{ 'User-Agent' = 'NeedleDive' }} -TimeoutSec 10; $r.tag_name",
        REPO_LATEST
    );
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!(
            "Update check failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let tag = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if tag.is_empty() {
        return Err("Update check returned no release.".into());
    }
    let remote = tag.trim_start_matches(['v', 'V']);
    let current = env!("CARGO_PKG_VERSION");
    Ok(is_newer(remote, current).then_some(tag))
}

fn is_newer(remote: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.parse().ok())
            .collect()
    };
    let (a, b) = (parse(remote), parse(current));
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hotkey_presets() {
        assert_eq!(parse_hotkey("Ctrl+Alt+Space"), Some((MOD_NOREPEAT | MOD_CONTROL | MOD_ALT, 0x20)));
        assert_eq!(parse_hotkey("Ctrl+Shift+F9"), Some((MOD_NOREPEAT | MOD_CONTROL | MOD_SHIFT, 0x78)));
        assert_eq!(parse_hotkey("Off"), None);
        assert_eq!(parse_hotkey(""), None);
        assert_eq!(
            parse_hotkey("Ctrl+Alt+Z"),
            Some((MOD_NOREPEAT | MOD_CONTROL | MOD_ALT, 'Z' as u32))
        );
        assert_eq!(parse_hotkey("Ctrl+Alt+NotAKey"), None);
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
    }

    #[test]
    fn parses_key_commands_and_combinations() {
        assert_eq!(parse_key_speech("click enter").as_deref(), Some("enter"));
        assert_eq!(parse_key_speech("Click A").as_deref(), Some("a"));
        assert_eq!(parse_key_speech("click B").as_deref(), Some("b"));
        assert_eq!(parse_key_speech("click the enter key").as_deref(), Some("enter"));
        assert_eq!(parse_key_speech("press ctrl shift t").as_deref(), Some("ctrl+shift+t"));
        assert_eq!(parse_key_speech("click ctrl shift plus t").as_deref(), Some("ctrl+shift+t"));
        assert_eq!(parse_key_speech("press ctrl+shift+t").as_deref(), Some("ctrl+shift+t"));
        assert_eq!(parse_key_speech("click ctrl + c").as_deref(), Some("ctrl+c"));
        assert_eq!(parse_key_speech("click ctrl shift plus").as_deref(), Some("ctrl+shift+plus"));
        assert_eq!(parse_key_speech("click the plus key").as_deref(), Some("plus"));
        assert_eq!(parse_key_speech("Press Escape").as_deref(), Some("esc"));
        assert_eq!(parse_key_speech("press shift f5").as_deref(), Some("shift+f5"));
        assert_eq!(parse_key_speech("press the space bar").as_deref(), Some("space"));
        assert_eq!(parse_key_speech("press page down").as_deref(), Some("pagedown"));
        assert_eq!(parse_key_speech("press down arrow").as_deref(), Some("down"));
        // Element clicks must stay element clicks.
        assert_eq!(parse_key_speech("click the Send button"), None);
        assert_eq!(parse_key_speech("click on the red button"), None);
        assert_eq!(parse_key_speech("click the YouTube Brazilian button"), None);
        assert_eq!(parse_key_speech("Click Send"), None);
        assert_eq!(key_display("ctrl+shift+t"), "Ctrl+Shift+T");
        assert_eq!(key_display("enter"), "Enter");
    }

    #[test]
    fn clipboard_round_trip() {
        let text = "NeedleDive clipboard test";
        clipboard_set(text).unwrap();
        assert_eq!(clipboard_get().unwrap(), text);
    }
}
