use crate::{
    actions, audio,
    cactus::{self, Cactus, Proposal},
    dialog,
    learning::{Learning, Term},
    memory::Memory,
    models,
    profile::Profile,
    screen, system, theme, tray, vlm, voice_log, voice_out, win,
};
use eframe::egui::{self, Color32, RichText};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    time::{Duration, Instant},
};

/// Logical size of the floating orb window. Larger than the orb itself so its red aura has room.
const ORB_WINDOW: f32 = 128.0;
/// Width of the centred content column in the full window.
const TAB_COLUMN: f32 = 860.0;
/// Gap in logical points between the orb window and the screen work-area edge. The window now
/// has room for the aura around the orb, so no gap keeps the orb where it was before.
const ORB_MARGIN: f32 = 0.0;
/// Speech-language presets offered in Settings (blank = auto-detect).
const SPEECH_LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("de", "German"),
    ("it", "Italian"),
    ("pt", "Portuguese"),
    ("nl", "Dutch"),
    ("pl", "Polish"),
    ("ru", "Russian"),
    ("uk", "Ukrainian"),
    ("tr", "Turkish"),
    ("ar", "Arabic"),
    ("hi", "Hindi"),
    ("zh", "Chinese"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("vi", "Vietnamese"),
    ("", "Auto-detect"),
];
/// Music services offered for "play <song or artist>" (opened in the default browser).
pub(crate) const MUSIC_SERVICES: &[(&str, &str)] = &[
    ("youtube", "YouTube (plays the top result)"),
    ("youtube_music", "YouTube Music"),
    ("spotify", "Spotify web"),
    ("apple_music", "Apple Music"),
];
/// Push-to-talk hotkey presets supported by the parser.
const HOTKEY_PRESETS: &[&str] = &[
    "Ctrl+Alt+Space",
    "Ctrl+Shift+Space",
    "Ctrl+Alt+D",
    "Ctrl+Alt+F8",
    "Ctrl+Alt+F9",
    "Ctrl+Shift+F9",
    "F9",
    "F10",
    "CapsLock",
];
const RELEASES_URL: &str = "https://github.com/SK-R-E-Z-A/needledive/releases/latest";
/// Most recent commands kept for the history list.
const HISTORY_LIMIT: usize = 40;

/// One executed command with its transcript, proposal and outcome for the history list.
#[derive(Clone)]
struct HistoryEntry {
    transcript: String,
    proposal: Option<Proposal>,
    label: String,
    outcome: String,
    success: bool,
}
/// What an "undo" can reverse.
#[derive(Clone)]
enum UndoOp {
    Closed(String),
    Opened(String),
}
#[derive(Clone)]
struct Reminder {
    due: Instant,
    text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum OrbCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}
impl OrbCorner {
    const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::TopRight => "Top right",
            Self::BottomLeft => "Bottom left",
            Self::BottomRight => "Bottom right",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StartupMode {
    Full,
    Orb,
    Background,
}
impl StartupMode {
    const ALL: [Self; 3] = [Self::Full, Self::Orb, Self::Background];
    fn label(self) -> &'static str {
        match self {
            Self::Full => "Full window",
            Self::Orb => "Floating orb",
            Self::Background => "Background (tray only)",
        }
    }
}

/// A screen rectangle in egui logical points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Area {
    fn from_px(rect: win::PxRect, pixels_per_point: f32) -> Self {
        let ppp = pixels_per_point.max(0.5);
        Self {
            x: rect.x as f32 / ppp,
            y: rect.y as f32 / ppp,
            w: rect.w as f32 / ppp,
            h: rect.h as f32 / ppp,
        }
    }
    /// Top-left position of a window of `size` at `corner`, kept inside the area.
    fn corner_pos(&self, corner: OrbCorner, size: f32, margin: f32) -> egui::Pos2 {
        let left = self.x + margin;
        let right = self.x + self.w - size - margin;
        let top = self.y + margin;
        let bottom = self.y + self.h - size - margin;
        let (x, y) = match corner {
            OrbCorner::TopLeft => (left, top),
            OrbCorner::TopRight => (right, top),
            OrbCorner::BottomLeft => (left, bottom),
            OrbCorner::BottomRight => (right, bottom),
        };
        egui::pos2(x.max(self.x), y.max(self.y))
    }
    /// Corner nearest to `point` (a window center). Ties prefer left/top.
    fn nearest_corner(&self, point: egui::Pos2) -> OrbCorner {
        let left = point.x < self.x + self.w * 0.5;
        let top = point.y < self.y + self.h * 0.5;
        match (left, top) {
            (true, true) => OrbCorner::TopLeft,
            (false, true) => OrbCorner::TopRight,
            (true, false) => OrbCorner::BottomLeft,
            (false, false) => OrbCorner::BottomRight,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    autonomy: u8,
    project: String,
    project_folder: String,
    runner: String,
    speech: String,
    command: String,
    speech_language: String,
    learn_routines: bool,
    auto_stop: bool,
    wake_word_enabled: bool,
    wake_word: String,
    continuous_listening: bool,
    endpoint_threshold: f32,
    endpoint_silence_ms: u32,
    always_on_top: bool,
    orb_corner: OrbCorner,
    startup_mode: StartupMode,
    setup_done: bool,
    vlm: vlm::VlmConfig,
    input_device: String,
    hotkey: String,
    hotkey_enabled: bool,
    dictation_mode: bool,
    start_with_windows: bool,
    sounds_enabled: bool,
    toasts_enabled: bool,
    /// Speak short replies (status lines, confirmation questions) with the Windows voice.
    spoken_replies: bool,
    music_service: String,
    /// "cactus" (default Whistle) or "tinyasr".
    speech_backend: String,
    tinyasr_model: String,
    tinyasr_vad: String,
}
impl Default for Settings {
    fn default() -> Self {
        let c = cactus::defaults(&data_dir());
        Self {
            autonomy: 0,
            project: "Default project".into(),
            project_folder: String::new(),
            runner: c.runner.display().to_string(),
            speech: c.speech.display().to_string(),
            command: c.command.display().to_string(),
            speech_language: "en".into(),
            learn_routines: false,
            auto_stop: true,
            wake_word_enabled: false,
            wake_word: "needledive".into(),
            continuous_listening: false,
            endpoint_threshold: 0.012,
            endpoint_silence_ms: 1100,
            always_on_top: false,
            orb_corner: OrbCorner::TopRight,
            startup_mode: StartupMode::Full,
            setup_done: false,
            vlm: vlm::VlmConfig::default(),
            input_device: String::new(),
            hotkey: "Ctrl+Alt+Space".into(),
            hotkey_enabled: false,
            dictation_mode: false,
            start_with_windows: false,
            sounds_enabled: true,
            toasts_enabled: true,
            spoken_replies: true,
            music_service: "youtube".into(),
            speech_backend: "cactus".into(),
            tinyasr_model: String::new(),
            tinyasr_vad: String::new(),
        }
    }
}
fn data_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("NEEDLEDIVE_HOME") {
        return PathBuf::from(home);
    }
    let manifest_data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    if manifest_data.is_dir() {
        return manifest_data;
    }
    // Release builds: fall back to a "data" folder beside the executable.
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("data")))
        .unwrap_or(manifest_data)
}
fn load_settings(root: &Path) -> Settings {
    fs::read(root.join("settings.json"))
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default()
}
/// Initial viewport so starting in orb or background mode does not flash a full-size window.
pub fn startup_viewport() -> egui::ViewportBuilder {
    let settings = load_settings(&data_dir());
    if !settings.setup_done {
        return egui::ViewportBuilder::default();
    }
    match settings.startup_mode {
        StartupMode::Full => egui::ViewportBuilder::default()
            .with_inner_size([960.0, 700.0])
            .with_min_inner_size([720.0, 520.0]),
        StartupMode::Orb => egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_inner_size([ORB_WINDOW, ORB_WINDOW]),
        StartupMode::Background => {
            let (x, y) = win::park_position();
            egui::ViewportBuilder::default()
                .with_decorations(false)
                .with_resizable(false)
                .with_inner_size([1.0, 1.0])
                .with_position([x as f32, y as f32])
        }
    }
}
enum Event {
    Apps(Result<Vec<String>, String>),
    Voice(Result<(String, String, Option<Proposal>), String>),
    Wake(Result<String, String>),
    Text(Result<Option<Proposal>, String>),
    Screen(Result<String, String>),
    Search(Result<Vec<String>, String>),
    Suggestion(Result<Option<Proposal>, String>),
    Models(bool, Result<Vec<String>, String>),
    VlmSetup(Result<String, String>),
    Hotkey,
    MicTest(Result<String, String>),
    Update(Result<Option<String>, String>),
    TinyAsr(Result<String, String>),
    /// Step timings for the voice request that follows it.
    VoiceTiming(voice_log::Timing),
}
enum Pending {
    Action(Proposal),
    SaveFile(PathBuf, String),
    ImportMemory(Memory),
    ImportLearning(Learning),
}

pub struct App {
    tray: Option<tray::Tray>,
    compact: bool,
    hidden: bool,
    startup_pending: bool,
    tool_window: bool,
    focus_frames: u8,
    quit_pending: Option<Instant>,
    full_rect: Option<egui::Rect>,
    orb_rect: Option<egui::Rect>,
    settings: Settings,
    memory: Memory,
    learning: Learning,
    profile: Profile,
    profile_new_field: String,
    profile_new_value: String,
    previous_window: isize,
    root: PathBuf,
    tx: mpsc::Sender<Event>,
    rx: mpsc::Receiver<Event>,
    capture: Option<audio::Capture>,
    wake_active: bool,
    continuous_active: bool,
    wake_capture: Option<audio::Capture>,
    wake_busy: bool,
    wake_queue: VecDeque<tempfile::NamedTempFile>,
    awaiting_command: bool,
    recent_missed: Vec<(String, Instant)>,
    busy: bool,
    model_busy: bool,
    vlm_setup_busy: bool,
    updates: Vec<String>,
    installed_apps: Vec<String>,
    app_filter: String,
    apps_busy: bool,
    tab: usize,
    status: String,
    transcript: String,
    heard: String,
    screen_text: String,
    project_text: String,
    search_results: Vec<String>,
    fact: String,
    fact_category: String,
    memory_filter: String,
    memory_current_only: bool,
    command: String,
    pending: Option<Pending>,
    /// Spoken replies; stopped by "stop" or when the microphone starts.
    speaker: voice_out::Speaker,
    /// A question waiting for an answer, e.g. "Which app should I close?".
    clarify: Option<dialog::Clarify>,
    /// The app named by the last open or focus, used for "close it".
    last_target: Option<String>,
    /// Step timings of the last voice request, shown on the Voice tab.
    last_timing: Option<voice_log::Timing>,
    file_path: String,
    editor: String,
    loaded_file: Option<PathBuf>,
    exchange_path: String,
    teach_heard: String,
    teach_intended: String,
    started: Instant,
    hotkey: Option<system::Hotkey>,
    history: Vec<HistoryEntry>,
    history_index: Option<usize>,
    undo_stack: Vec<UndoOp>,
    reminders: Vec<Reminder>,
    routine_queue: VecDeque<String>,
    routine_running: Option<String>,
    /// Non-zero while a chained command's steps are executing; suppresses routine learning.
    chain_depth: u8,
    dictating: bool,
    test_capture: Option<audio::Capture>,
    test_result: String,
    input_devices: Vec<String>,
    learning_path: String,
    update_busy: bool,
    update_latest: Option<String>,
    update_status: String,
    hotkey_pressed: bool,
    routine_name: String,
    routine_steps: String,
}
impl App {
    pub fn new(ctx: egui::Context) -> Self {
        let root = data_dir();
        let settings = load_settings(&root);
        let memory = Memory::load(&root.join("memory.json"));
        let learning = Learning::load(&root.join("learning.json"));
        let profile = Profile::load(&root.join("profile.json"));
        let (tx, rx) = mpsc::channel();
        let tray_result = tray::Tray::new(ctx.clone());
        let tray_error = tray_result.as_ref().err().cloned();
        let initial_hotkey = if settings.hotkey_enabled {
            settings.hotkey.clone()
        } else {
            String::new()
        };
        let hotkey_tx = tx.clone();
        let hotkey_ctx = ctx.clone();
        let hotkey = Some(system::spawn_hotkey(&initial_hotkey, move || {
            let _ = hotkey_tx.send(Event::Hotkey);
            hotkey_ctx.request_repaint();
        }));
        let learning_path = root.join("learning-export.json").display().to_string();
        if settings.always_on_top {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                egui::WindowLevel::AlwaysOnTop,
            ));
        }
        let startup_mode = if settings.setup_done {
            settings.startup_mode
        } else {
            StartupMode::Full
        };
        let compact = startup_mode != StartupMode::Full;
        let app = Self {
            tray: tray_result.ok(),
            compact,
            hidden: startup_mode == StartupMode::Background,
            startup_pending: compact,
            tool_window: false,
            focus_frames: 0,
            quit_pending: None,
            full_rect: None,
            orb_rect: None,
            settings,
            memory,
            learning,
            profile,
            profile_new_field: String::new(),
            profile_new_value: String::new(),
            previous_window: 0,
            root,
            tx,
            rx,
            capture: None,
            wake_active: false,
            continuous_active: false,
            wake_capture: None,
            wake_busy: false,
            wake_queue: VecDeque::new(),
            awaiting_command: false,
            recent_missed: Vec::new(),
            busy: false,
            model_busy: true,
            vlm_setup_busy: false,
            updates: vec![],
            installed_apps: vec![],
            app_filter: String::new(),
            apps_busy: false,
            tab: 0,
            status: tray_error
                .map(|e| format!("Tray unavailable: {e}"))
                .unwrap_or_else(|| "Ready".into()),
            transcript: String::new(),
            heard: String::new(),
            screen_text: String::new(),
            project_text: String::new(),
            search_results: Vec::new(),
            fact: String::new(),
            fact_category: "architecture".into(),
            memory_filter: String::new(),
            memory_current_only: false,
            command: String::new(),
            pending: None,
            speaker: voice_out::Speaker::default(),
            clarify: None,
            last_target: None,
            last_timing: None,
            file_path: String::new(),
            editor: String::new(),
            loaded_file: None,
            exchange_path: String::new(),
            teach_heard: String::new(),
            teach_intended: String::new(),
            started: Instant::now(),
            hotkey,
            history: Vec::new(),
            history_index: None,
            undo_stack: Vec::new(),
            reminders: Vec::new(),
            routine_queue: VecDeque::new(),
            routine_running: None,
            chain_depth: 0,
            dictating: false,
            test_capture: None,
            test_result: String::new(),
            input_devices: audio::input_devices(),
            learning_path,
            update_busy: false,
            update_latest: None,
            update_status: format!("Installed version v{}", env!("CARGO_PKG_VERSION")),
            hotkey_pressed: false,
            routine_name: String::new(),
            routine_steps: String::new(),
        };
        app.check_models(false);
        app
    }
    /// Applies the hotkey setting immediately (blank spec unregisters it).
    fn sync_hotkey(&mut self) {
        let spec = if self.settings.hotkey_enabled {
            self.settings.hotkey.clone()
        } else {
            String::new()
        };
        let parsed = system::parse_hotkey(&spec);
        if parsed.is_none() && !spec.trim().is_empty() {
            self.status = format!("Unsupported hotkey: {}", self.settings.hotkey);
        }
        let ok = self.hotkey.as_ref().is_some_and(|h| h.set(&spec));
        if parsed.is_some() && !ok {
            self.status = format!(
                "Hotkey {} is already used by another app — pick another",
                self.settings.hotkey
            );
        }
    }
    /// Handles the global push-to-talk hotkey: toggles recording on and off.
    fn on_hotkey(&mut self, ctx: &egui::Context) {
        if self.capture.is_some() {
            self.listen();
            return;
        }
        if self.busy || self.pending.is_some() || self.test_capture.is_some() {
            return;
        }
        self.dictating = self.settings.dictation_mode;
        self.continuous_active = false;
        self.wake_capture = None;
        self.listen();
        if self.capture.is_none() {
            self.dictating = false;
        } else if self.settings.toasts_enabled && self.compact {
            system::toast(
                "NeedleDive",
                if self.dictating {
                    "Dictating — press the hotkey again or pause to finish"
                } else {
                    "Listening — press the hotkey again or pause to send"
                },
            );
        }
        ctx.request_repaint();
    }
    fn start_test_mic(&mut self) {
        if self.test_capture.is_some() {
            self.test_capture = None;
            return;
        }
        let cfg = audio::EndpointConfig {
            threshold: self.settings.endpoint_threshold.clamp(0.002, 0.1),
            silence_ms: 1500,
        };
        match audio::start_with_config_device(cfg, Some(&self.settings.input_device)) {
            Ok(c) => {
                self.test_capture = Some(c);
                self.test_result = "Speak a test phrase…".into();
            }
            Err(e) => self.test_result = format!("Microphone: {e}"),
        }
    }
    fn advance_routine(&mut self) {
        let Some(name) = self.routine_running.clone() else {
            return;
        };
        if self.pending.is_some() || self.busy {
            return;
        }
        if let Some(step) = self.routine_queue.pop_front() {
            self.status = format!("Routine {name} · {step}");
            self.interpret(step);
        } else {
            self.routine_running = None;
            self.status = format!("Routine “{name}” finished");
        }
    }
    fn stop_routine(&mut self, note: &str) {
        if let Some(name) = self.routine_running.take() {
            self.routine_queue.clear();
            self.status = format!("Routine “{name}” stopped: {note}");
        }
    }
    fn push_history(&mut self, p: Option<&Proposal>, outcome: String, success: bool) {
        if self.history.len() >= HISTORY_LIMIT {
            self.history.remove(0);
        }
        let label = p
            .map(|p| p.label().replace('\n', " "))
            .unwrap_or_default();
        self.history.push(HistoryEntry {
            transcript: self.transcript.clone(),
            proposal: p.cloned(),
            label,
            outcome,
            success,
        });
        self.history_index = Some(self.history.len() - 1);
    }
    fn check_models(&self, download: bool) {
        let root = self.root.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Event::Models(download, models::check(&root, download)));
        });
    }
    fn cactus(&self) -> Cactus {
        let (tinyasr_model, tinyasr_vad) = crate::tinyasr_local::resolve(
            &self.root,
            &self.settings.tinyasr_model,
            &self.settings.tinyasr_vad,
        );
        Cactus {
            runner: self.settings.runner.clone().into(),
            speech: self.settings.speech.clone().into(),
            command: self.settings.command.clone().into(),
            speech_backend: self.settings.speech_backend.clone(),
            tinyasr_model,
            tinyasr_vad,
        }
    }
    fn write_settings(&self) -> Result<(), String> {
        fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        fs::write(
            self.root.join("settings.json"),
            serde_json::to_vec_pretty(&self.settings).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    }
    fn save_settings(&mut self) {
        self.status = self.write_settings().err().unwrap_or_else(|| "Settings saved".into());
    }
    /// Saves a preference change without replacing the status line.
    fn persist_settings(&mut self) {
        if let Err(e) = self.write_settings() {
            self.status = e;
        }
    }
    /// Writes memory to disk without touching the status line on success, so background
    /// bookkeeping (routine counts, imports) never replaces the action's real result or toast.
    fn save_memory(&mut self) -> bool {
        match self.memory.save(&self.root.join("memory.json")) {
            Ok(()) => true,
            Err(e) => {
                self.status = e;
                self.memory = Memory::load(&self.root.join("memory.json"));
                false
            }
        }
    }
    fn save_learning(&mut self) {
        if let Err(e) = self.learning.save(&self.root.join("learning.json")) {
            self.status = e;
        }
    }
    fn save_profile(&mut self) {
        if let Err(e) = self.profile.save(&self.root.join("profile.json")) {
            self.status = e;
        }
    }
    /// Returns focus to the last external window when NeedleDive itself (orb, full
    /// window) is foreground, so keyboard and click actions reach the user's app.
    fn return_to_external_window(&self) -> bool {
        let fg = win::foreground_window();
        if win::is_own_window(fg)
            && win::is_window(self.previous_window)
            && !win::is_own_window(self.previous_window)
        {
            win::bring_to_front(self.previous_window as *mut std::ffi::c_void);
            std::thread::sleep(Duration::from_millis(180));
            true
        } else {
            false
        }
    }
    /// Types into the focused box of the foreground window. When NeedleDive itself is
    /// foreground (orb, full window), returns to the last external window first.
    fn type_into_focused(&self, text: &str) -> Result<String, String> {
        self.return_to_external_window();
        actions::type_unicode(text)
    }
    fn learn_keywords(&self) -> Vec<String> {
        self.learning.keywords(96)
    }
    /// Records a heard → intended correction and reports newly learned pairs.
    fn learn_from_correction(&mut self, heard: &str, intended: &str) -> Option<String> {
        if heard.trim().is_empty() || intended.trim().is_empty() {
            return None;
        }
        let (changed, created) = self.learning.learn_pair(heard, intended);
        if changed {
            self.save_learning();
        }
        if created.is_empty() {
            None
        } else {
            let note = created
                .iter()
                .take(2)
                .map(|(h, i)| format!("“{h}” as “{i}”"))
                .collect::<Vec<_>>()
                .join(", ");
            Some(format!("Learned {note}"))
        }
    }
    /// Learns word-level corrections from a voice-app fix (misheard verb or
    /// app/window name) and reports newly learned pairs.
    fn learn_voice_fix(&mut self, heard: &str, intended: &str) -> Option<String> {
        if heard.trim().is_empty() || intended.trim().is_empty() {
            return None;
        }
        let (changed, created) = self.learning.learn_voice_fix(heard, intended);
        if changed {
            self.save_learning();
        }
        if created.is_empty() {
            None
        } else {
            let note = created
                .iter()
                .take(2)
                .map(|(h, i)| format!("“{h}” as “{i}”"))
                .collect::<Vec<_>>()
                .join(", ");
            Some(format!("Learned {note}"))
        }
    }
    /// Clusters similar unrecognized transcripts (within two minutes) and
    /// accepts a majority-vote fuzzy command once at least two variants agree.
    fn retry_from_similar_misses(&mut self, text: &str) -> Option<String> {
        let now = Instant::now();
        self.recent_missed
            .retain(|(_, t)| now.duration_since(*t) < Duration::from_secs(120));
        let mut cluster: Vec<String> = self
            .recent_missed
            .iter()
            .filter(|(t, _)| actions::similar_transcripts(t, text))
            .map(|(t, _)| t.clone())
            .collect();
        if !cluster.is_empty() {
            cluster.push(text.to_owned());
            if let Some(command) = actions::resolve_similar_commands(&cluster) {
                self.recent_missed.clear();
                return Some(command);
            }
        }
        if !self.recent_missed.iter().any(|(t, _)| t == text) {
            self.recent_missed.push((text.to_owned(), now));
        }
        while self.recent_missed.len() > 6 {
            self.recent_missed.remove(0);
        }
        None
    }
    /// Reinforces vocabulary from a successful command (voice or typed).
    fn observe_usage(&mut self, p: &Proposal) {
        if !self.learning.enabled || self.transcript.trim().is_empty() {
            return;
        }
        let extras: Vec<String> = p.argument().map(str::to_owned).into_iter().collect();
        if self.learning.observe(&self.transcript, &extras) {
            self.save_learning();
        }
    }
    fn context(&self) -> String {
        let facts = self.memory.context(&self.settings.project);
        let mut context = format!(
            "Project: {}\nUser-reviewed architecture facts:\n{}",
            self.settings.project, facts
        );
        let vocabulary = self.learning.keywords(40);
        if !vocabulary.is_empty() {
            context.push_str("\nWords the user commonly says (for spelling): ");
            context.push_str(&vocabulary.join(", "));
        }
        if !self.screen_text.is_empty() {
            context.push_str("\nTemporary screen text, provided by the user for this session:\n");
            context.extend(self.screen_text.chars().take(4000));
        }
        if !self.project_text.is_empty() {
            context.push_str("\nTemporary project documentation:\n");
            context.extend(self.project_text.chars().take(12000));
        }
        context
    }
    fn endpoint_config(&self) -> audio::EndpointConfig {
        audio::EndpointConfig {
            threshold: self.settings.endpoint_threshold.clamp(0.002, 0.1),
            silence_ms: self.settings.endpoint_silence_ms.clamp(300, 4000),
        }
    }
    fn start_wake_listening(&mut self) {
        if !self.settings.wake_word_enabled || self.settings.wake_word.trim().is_empty() {
            self.status = "Enable wake-word listening and set a phrase in Settings first.".into();
            return;
        }
        self.wake_active = true;
        self.awaiting_command = false;
        self.wake_queue.clear();
        self.status = format!(
            "Wake-word listening for “{}”",
            self.settings.wake_word.trim()
        );
    }
    fn stop_wake_listening(&mut self) {
        self.wake_active = false;
        self.continuous_active = false;
        self.wake_capture = None;
        self.awaiting_command = false;
        self.wake_queue.clear();
        self.status = "Listening stopped".into();
    }
    fn start_continuous_listening(&mut self) {
        if !self.settings.continuous_listening {
            self.settings.continuous_listening = true;
        }
        if self.wake_active {
            self.awaiting_command = true;
        } else {
            self.wake_capture = None;
        }
        self.continuous_active = true;
        self.status = "Continuous listening active · say “stop listening” to pause".into();
    }
    fn spawn_wake_transcription(&mut self, wav: tempfile::NamedTempFile) {
        let tx = self.tx.clone();
        let cactus = self.cactus();
        let keywords = self.learn_keywords();
        let language = self.settings.speech_language.clone();
        self.wake_busy = true;
        std::thread::spawn(move || {
            let res = cactus.transcribe(wav.path(), &keywords, &language);
            drop(wav);
            let _ = tx.send(Event::Wake(res));
        });
    }
    fn dispatch_wake_queue(&mut self) {
        if !self.wake_active || self.wake_busy || self.busy || self.pending.is_some() {
            return;
        }
        if let Some(wav) = self.wake_queue.pop_front() {
            self.spawn_wake_transcription(wav);
        }
    }
    fn handle_wake_command(&mut self, heard: String, rest: String) {
        let learned = self.learning.apply(&rest);
        let corrected = actions::correct_voice_app(&learned);
        let notes: Vec<String> = [
            self.learn_from_correction(&rest, &corrected),
            self.learn_voice_fix(&rest, &corrected),
        ]
        .into_iter()
        .flatten()
        .collect();
        let cleaned = cactus::clean_command(&corrected)
            .trim_end_matches(['.', ',', '?', '!'])
            .to_lowercase();
        if self.continuous_active && matches!(cleaned.as_str(), "stop listening" | "go to sleep") {
            self.continuous_active = false;
            self.awaiting_command = false;
            self.wake_queue.clear();
            if !self.wake_active {
                self.wake_capture = None;
            }
            self.status = "Continuous listening paused".into();
            return;
        }
        self.transcript = corrected.clone();
        self.interpret(corrected);
        self.heard = heard;
        if !notes.is_empty() {
            self.status = format!("{} · {}", self.status, notes.join(" · "));
        }
    }
    fn record_successful_routine(&mut self, p: &Proposal) {
        if self.chain_depth > 0 {
            return;
        }
        if self.settings.learn_routines && !self.transcript.trim().is_empty() {
            if let Some(name) = p.routine_name() {
                self.memory
                    .record_routine(&self.settings.project, &self.transcript, &name);
                self.save_memory();
            }
        }
    }
    /// Opens the chosen microphone. When that device is unplugged or renamed, falls back to
    /// the system default and says so, so a missing device never silently stops listening.
    fn open_mic(&self, config: audio::EndpointConfig) -> Result<(audio::Capture, bool), String> {
        let chosen = self.settings.input_device.trim();
        match audio::start_with_config_device(config, Some(chosen)) {
            Ok(capture) => Ok((capture, false)),
            Err(e) if !chosen.is_empty() && e.contains("was not found") => {
                audio::start_with_config_device(config, None).map(|c| (c, true))
            }
            Err(e) => Err(e),
        }
    }
    /// Speaks a short reply when spoken replies are on.
    fn say(&mut self, text: &str) {
        if self.settings.spoken_replies {
            self.speaker.say(text);
        }
    }
    /// Asks the user which target a bare verb such as "close" applies to.
    fn ask_target(&mut self, verb: &str) {
        let question = dialog::question(verb);
        self.status = question.clone();
        self.say(&question);
        self.clarify = Some(dialog::Clarify {
            verb: verb.to_owned(),
        });
    }
    /// Handles spoken follow-ups before a command is interpreted: stop, yes/no for a pending
    /// confirmation, answers to a question, and pronouns such as "close it". Returns true when
    /// the utterance was handled here.
    fn answer_dialog(&mut self, cleaned: &str, text: &str) -> bool {
        if dialog::is_stop(cleaned) {
            // Stopping also declines a pending confirmation: nothing runs unless it is confirmed.
            self.speaker.stop();
            self.clarify = None;
            if self.pending.take().is_some() {
                self.stop_routine("canceled");
                self.status = "Stopped · nothing was run".into();
            } else {
                self.status = "Stopped".into();
            }
            return true;
        }
        if self.pending.is_some() {
            if dialog::is_yes(cleaned) {
                if let Some(p) = self.pending.take() {
                    self.confirm(p);
                }
                return true;
            }
            if dialog::is_no(cleaned) {
                self.pending = None;
                self.stop_routine("canceled");
                self.status = "Canceled".into();
                self.say("Canceled.");
                return true;
            }
        }
        if let Some(clarify) = self.clarify.take() {
            let answer = text.trim().trim_end_matches(['.', ',', '?', '!']);
            if !answer.is_empty() {
                let command = dialog::complete(&clarify.verb, answer);
                self.transcript = command.clone();
                self.interpret(command);
                return true;
            }
        }
        if let Some(verb) = dialog::referent_verb(cleaned) {
            match self.last_target.clone() {
                Some(target) => {
                    let command = dialog::complete(verb, &target);
                    self.transcript = command.clone();
                    self.interpret(command);
                }
                None => self.ask_target(verb),
            }
            return true;
        }
        if let Some(verb) = dialog::bare_verb(cleaned) {
            self.ask_target(verb);
            return true;
        }
        false
    }
    fn listen(&mut self) {
        if let Some(capture) = self.capture.take() {
            match capture.finish() {
                Ok(wav) => {
                    let tx = self.tx.clone();
                    let cactus = self.cactus();
                    let context = self.context();
                    let memory = self.memory.clone();
                    let learning = self.learning.clone();
                    let keywords = self.learn_keywords();
                    let language = self.settings.speech_language.clone();
                    let project = self.settings.project.clone();
                    let learn = self.settings.learn_routines;
                    let dictate = self.dictating;
                    self.busy = true;
                    self.status = if dictate {
                        "Transcribing dictation…".into()
                    } else {
                        "Transcribing and interpreting…".into()
                    };
                    std::thread::spawn(move || {
                        let started = Instant::now();
                        let mut transcribe_ms = 0;
                        let result = (|| {
                            let heard = cactus.transcribe(wav.path(), &keywords, &language)?;
                            transcribe_ms = started.elapsed().as_millis();
                            let learned = learning.apply(&heard);
                            let text = actions::correct_voice_app(&learned);
                            if dictate {
                                return Ok((heard, text, None));
                            }
                            if let Some((name, steps)) = memory.find_sequence(&text) {
                                if !steps.is_empty() {
                                    return Ok((heard, text, Some(Proposal::RunRoutine(name))));
                                }
                            }
                            let cached = if learn {
                                memory
                                    .routine(&project, &text)
                                    .and_then(Proposal::from_routine)
                            } else {
                                None
                            };
                            let proposal = if cached.is_some() {
                                cached
                            } else if text.is_empty() {
                                None
                            } else {
                                cactus.propose(&text, &context)?
                            };
                            Ok((heard, text, proposal))
                        })();
                        let understand_ms = started.elapsed().as_millis().saturating_sub(transcribe_ms);
                        let proposed = matches!(&result, Ok((_, _, Some(_))));
                        drop(wav);
                        let _ = tx.send(Event::VoiceTiming(voice_log::Timing {
                            transcribe_ms,
                            understand_ms,
                            proposed,
                        }));
                        let _ = tx.send(Event::Voice(result));
                    });
                }
                Err(e) => {
                    self.status = e;
                    self.dictating = false;
                }
            }
        } else if !self.busy {
            self.wake_capture = None;
            let config = self.endpoint_config();
            match self.open_mic(config) {
                Ok((c, fell_back)) => {
                    self.speaker.stop();
                    self.capture = Some(c);
                    if self.settings.sounds_enabled {
                        system::beep(system::Beep::Start);
                    }
                    self.status = if self.dictating {
                        "Dictating · speak now".into()
                    } else {
                        "Listening · click to send".into()
                    };
                    if fell_back {
                        self.status.push_str(" · chosen microphone not found, using the default");
                    }
                }
                Err(e) => {
                    self.status = format!("Microphone: {e}");
                    self.dictating = false;
                }
            }
        }
    }
    /// Typed commands get the same understanding as spoken ones: learned
    /// corrections first, then misheard-verb and app-name recovery.
    fn understand_typed(&self, text: &str) -> String {
        let learned = self.learning.apply(text);
        actions::correct_voice_app(&learned)
    }
    fn interpret(&mut self, text: String) {
        if text.trim().is_empty() || self.busy {
            return;
        }
        let tx = self.tx.clone();
        let cactus = self.cactus();
        let context = self.context();
        self.transcript = text.clone();
        self.heard.clear();
        if let Some((name, steps)) = self.memory.find_sequence(&text) {
            if !steps.is_empty() {
                self.proposal(Some(Proposal::RunRoutine(name)));
                return;
            }
        }
        if self.settings.learn_routines {
            if let Some(p) = self
                .memory
                .routine(&self.settings.project, &text)
                .and_then(Proposal::from_routine)
            {
                self.proposal(Some(p));
                return;
            }
        }
        self.busy = true;
        self.status = "Interpreting…".into();
        std::thread::spawn(move || {
            let _ = tx.send(Event::Text(cactus.propose(&text, &context)));
        });
    }
    fn screen(&mut self) {
        if self.busy || self.capture.is_some() {
            return;
        }
        let tx = self.tx.clone();
        self.busy = true;
        self.status = "Switch to the screen you want read. Capturing in 3 seconds…".into();
        std::thread::spawn(move || {
            let _ = tx.send(Event::Screen(screen::read_primary_screen()));
        });
    }
    fn receive(&mut self) {
        while let Ok(event) = self.rx.try_recv() {
            if let Event::Hotkey = event {
                self.hotkey_pressed = true;
                continue;
            }
            if let Event::MicTest(result) = event {
                self.test_result = match result {
                    Ok(text) if text.trim().is_empty() => {
                        "Heard no words — check the microphone and level meter.".into()
                    }
                    Ok(text) => format!("Microphone test heard: {text}"),
                    Err(e) => format!("Microphone test failed: {e}"),
                };
                continue;
            }
            if let Event::VoiceTiming(timing) = event {
                voice_log::append(&self.root, &timing);
                self.last_timing = Some(timing);
                continue;
            }
            if let Event::Update(result) = event {
                self.update_busy = false;
                match result {
                    Ok(Some(tag)) => {
                        self.update_status = format!("Update available: {tag}");
                        self.update_latest = Some(tag);
                    }
                    Ok(None) => {
                        self.update_latest = None;
                        self.update_status =
                            format!("Up to date (v{})", env!("CARGO_PKG_VERSION"));
                    }
                    Err(e) => self.update_status = e,
                }
                continue;
            }
            if let Event::TinyAsr(result) = event {
                self.model_busy = false;
                self.status = match result {
                    Ok(msg) => msg,
                    Err(e) => e,
                };
                continue;
            }
            if let Event::Apps(result) = event {
                self.apps_busy = false;
                match result {
                    Ok(names) => {
                        self.status = format!("Found {} launchable apps", names.len());
                        self.installed_apps = names;
                    }
                    Err(e) => self.status = e,
                }
                continue;
            }
            if let Event::VlmSetup(result) = event {
                self.vlm_setup_busy = false;
                match result {
                    Ok(msg) => {
                        self.settings.vlm.preset = vlm::VlmPreset::Qwen25Vl3b;
                        self.settings.setup_done = true;
                        self.save_settings();
                        self.status = msg;
                    }
                    Err(e) => self.status = e,
                }
                continue;
            }
            if let Event::Models(download, result) = event {
                self.model_busy = false;
                match result {
                    Ok(updates) => {
                        self.updates = if download { vec![] } else { updates };
                        if download {
                            self.status = "Recommended models updated".into();
                        } else if !self.updates.is_empty() {
                            self.status = "Model updates available in Settings".into();
                        }
                    }
                    Err(e) => {
                        if download {
                            self.status = e;
                        }
                    }
                }
                continue;
            }
            if let Event::Wake(result) = event {
                self.wake_busy = false;
                match result {
                    Ok(heard) if self.wake_active => {
                        let matched = cactus::wake_word_match(&heard, &self.settings.wake_word)
                            .or_else(|| {
                                if self
                                    .settings
                                    .wake_word
                                    .trim()
                                    .eq_ignore_ascii_case("needledive")
                                {
                                    cactus::wake_word_match(&heard, "hey needle")
                                } else {
                                    None
                                }
                            });
                        if matched.is_some() {
                            // Barge-in: the wake word interrupts any spoken reply.
                            self.speaker.stop();
                        }
                        if self.awaiting_command {
                            self.awaiting_command =
                                self.continuous_active && self.wake_active;
                            if !heard.trim().is_empty() {
                                self.handle_wake_command(heard.clone(), heard);
                            }
                            if !self.continuous_active {
                                self.awaiting_command = false;
                                self.wake_queue.clear();
                            }
                        } else if let Some(rest) = matched {
                            self.awaiting_command =
                                self.continuous_active && self.wake_active;
                            if rest.is_empty() {
                                self.heard = heard;
                                self.status = "Wake word heard · speak your command".into();
                                if self.settings.sounds_enabled {
                                    system::beep(system::Beep::Start);
                                }
                                self.awaiting_command = true;
                            } else {
                                self.handle_wake_command(heard.clone(), rest);
                                self.awaiting_command =
                                    self.continuous_active && self.wake_active;
                                if !self.continuous_active {
                                    self.wake_queue.clear();
                                }
                            }
                        }
                        if self.wake_active {
                            self.dispatch_wake_queue();
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        self.wake_active = false;
                        self.awaiting_command = false;
                        self.wake_queue.clear();
                        self.status = format!("Wake listening stopped: {e}");
                    }
                }
                continue;
            }
            self.busy = false;
            match event {
                Event::TinyAsr(_) | Event::VoiceTiming(_) => {}
                Event::Voice(Ok((heard, text, action))) => {
                    self.heard = heard.clone();
                    self.transcript = text.clone();
                    let mut notes: Vec<String> = self
                        .learn_from_correction(&heard, &text)
                        .into_iter()
                        .collect();
                    let cleaned = cactus::clean_command(&text)
                        .trim_end_matches(['.', ',', '?', '!'])
                        .to_lowercase();
                    if !self.dictating && self.answer_dialog(&cleaned, &text) {
                        // Answered as a follow-up (stop, yes/no, question or pronoun).
                    } else if self.dictating {
                        self.dictating = false;
                        if text.trim().is_empty() {
                            if !self.continuous_active {
                                self.status = "Dictation: no speech recognized".into();
                            }
                        } else {
                            self.status = match self.type_into_focused(&text) {
                                Ok(msg) => format!("Dictated: {msg}"),
                                Err(e) => format!("Dictation failed: {e}"),
                            };
                            if self.settings.sounds_enabled {
                                system::beep(system::Beep::Done);
                            }
                        }
                    } else if self.continuous_active
                        && matches!(cleaned.as_str(), "stop listening" | "go to sleep")
                    {
                        self.continuous_active = false;
                        self.capture = None;
                        self.status = "Continuous listening paused".into();
                    } else {
                        notes.extend(self.learn_voice_fix(&heard, &text));
                        if action.is_some() {
                            self.recent_missed.clear();
                            self.proposal(action);
                        } else {
                            let mut retried = false;
                            if !text.trim().is_empty() {
                                if let Some(command) = self.retry_from_similar_misses(&text) {
                                    notes.extend(self.learn_voice_fix(&text, &command));
                                    self.transcript = command.clone();
                                    self.interpret(command);
                                    retried = true;
                                }
                            }
                            if !retried {
                                self.proposal(None);
                            }
                        }
                    }
                    if !notes.is_empty() {
                        self.status = format!("{} · {}", self.status, notes.join(" · "));
                    }
                }
                Event::Text(Ok(action)) => {
                    if action.is_some() {
                        self.recent_missed.clear();
                        self.proposal(action);
                    } else {
                        let text = self.transcript.clone();
                        let mut retried = false;
                        if !text.trim().is_empty() {
                            if let Some(command) = self.retry_from_similar_misses(&text) {
                                let note = self.learn_voice_fix(&text, &command);
                                self.transcript = command.clone();
                                self.interpret(command);
                                retried = true;
                                if let Some(note) = note {
                                    self.status = format!("{} · {note}", self.status);
                                }
                            }
                        }
                        if !retried {
                            self.proposal(None);
                        }
                    }
                }
                Event::Voice(Err(e)) | Event::Text(Err(e)) | Event::Screen(Err(e)) => {
                    self.dictating = false;
                    self.status = e
                }
                Event::Search(Ok(files)) => {
                    self.status = format!("Found {} matching files", files.len());
                    self.search_results = files;
                    self.tab = 1;
                }
                Event::Search(Err(e)) => self.status = e,
                Event::Suggestion(Ok(Some(Proposal::Remember(fact)))) => {
                    self.pending = Some(Pending::Action(Proposal::Remember(fact)));
                }
                Event::Suggestion(Ok(_)) => {
                    self.status = "No suitable fact proposed. Write one manually in Memory.".into()
                }
                Event::Suggestion(Err(e)) => self.status = e,
                Event::Models(..)
                | Event::Apps(_)
                | Event::Wake(_)
                | Event::VlmSetup(_)
                | Event::Hotkey
                | Event::MicTest(_)
                | Event::Update(_) => unreachable!(),
                Event::Screen(Ok(text)) => {
                    self.screen_text = text;
                    self.tab = 1;
                    self.status =
                        "Screen text captured in memory only. Review before saving facts.".into();
                }
            }
        }
    }
    /// Whether a proposal can run without confirmation in Smart mode.
    fn auto_allowed(p: &Proposal) -> bool {
        match p {
            Proposal::Calculator
            | Proposal::Notepad
            | Proposal::Application(_)
            | Proposal::Project
            | Proposal::Folder(_)
            | Proposal::File(_)
            | Proposal::Website(_)
            | Proposal::Settings
            | Proposal::SettingsPage(_)
            | Proposal::Search(_)
            | Proposal::Screen
            | Proposal::Scroll(_)
            | Proposal::Focus(_)
            | Proposal::Undo
            | Proposal::Reopen(_)
            | Proposal::Volume(_)
            | Proposal::Media(_)
            | Proposal::Copy
            | Proposal::Paste
            | Proposal::Remind { .. }
            | Proposal::RunRoutine(_)
            | Proposal::PlayMusic(_)
            | Proposal::FillForm { .. }
            | Proposal::ProfileUpdate { .. } => true,
            Proposal::Chain(steps) => steps.iter().all(Self::auto_allowed),
            _ => false,
        }
    }
    fn proposal(&mut self, action: Option<Proposal>) {
        match action {
            Some(p) if self.settings.autonomy == 2 => self.execute(p),
            Some(p) if self.settings.autonomy == 1 && Self::auto_allowed(&p) => self.execute(p),
            Some(p) => {
                if self.settings.sounds_enabled {
                    system::beep(system::Beep::Confirm);
                }
                let question = format!(
                    "{}. Say yes to confirm or no to cancel.",
                    p.label().replace('\n', " ")
                );
                self.say(&question);
                self.pending = Some(Pending::Action(p));
            }
            None => {
                let heard = self.transcript.trim().to_owned();
                let outcome = if heard.is_empty() {
                    "No supported action identified".to_owned()
                } else {
                    format!(
                        "Didn’t catch a command in “{heard}”. Try “open Notepad”, “close Chrome”, “scroll down”, “play <song>” or “type <text>”."
                    )
                };
                self.push_history(None, outcome.clone(), false);
                if self.routine_running.is_some() {
                    self.stop_routine(&outcome);
                } else {
                    self.say(&outcome);
                    self.status = outcome;
                }
            }
        }
    }
    fn report(&mut self, result: Result<String, String>) {
        self.status = result.unwrap_or_else(|e| e);
    }
    fn execute(&mut self, p: Proposal) {
        if let Proposal::Chain(steps) = p {
            self.chain_depth = self.chain_depth.saturating_add(1);
            for (index, step) in steps.into_iter().enumerate() {
                if index > 0 {
                    std::thread::sleep(Duration::from_millis(120));
                }
                self.execute(step);
                if !self.history.last().is_some_and(|h| h.success) {
                    break;
                }
            }
            self.chain_depth = self.chain_depth.saturating_sub(1);
            return;
        }
        let mut succeeded = false;
        let snapshot = p.clone();
        self.push_history(Some(&p), String::new(), false);
        let history_index = self.history_index;
        match p {
            Proposal::Chain(_) => unreachable!("chains are expanded before execution"),
            Proposal::Calculator | Proposal::Notepad => {
                let exe = if matches!(p, Proposal::Calculator) {
                    "calc.exe"
                } else {
                    "notepad.exe"
                };
                self.status = match Command::new(exe).spawn() {
                    Ok(_) => {
                        succeeded = true;
                        let name = if matches!(p, Proposal::Calculator) {
                            "Calculator"
                        } else {
                            "Notepad"
                        };
                        self.push_undo(UndoOp::Opened(name.into()));
                        format!("Opened {exe}")
                    }
                    Err(e) => e.to_string(),
                };
            }
            Proposal::Remember(fact) => {
                succeeded = self
                    .memory
                    .add(&self.settings.project, &fact, "voice or typed request");
                self.save_memory();
            }
            Proposal::Application(name) => {
                let r = actions::open_application(&name);
                succeeded = r.is_ok();
                if succeeded {
                    self.last_target = Some(name.clone());
                    self.push_undo(UndoOp::Opened(name));
                }
                self.report(r);
            }
            Proposal::Close(name) => {
                let r = actions::close_application(&name);
                succeeded = r.is_ok();
                if succeeded {
                    self.last_target = None;
                    self.push_undo(UndoOp::Closed(name));
                }
                self.report(r);
            }
            Proposal::Resize { target, action } => {
                let r = actions::resize_window(target.as_deref(), &action);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Click(name) => {
                self.return_to_external_window();
                let r = actions::click_element(&name);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::PressKey(keys) => {
                self.return_to_external_window();
                let r = system::press_keys(&keys);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::TypeText { target, text } => {
                let r = match target.as_deref() {
                    Some(t) => actions::type_in_element(Some(t), &text),
                    None => self.type_into_focused(&text),
                };
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Project => {
                let folder = self.settings.project_folder.clone();
                let r = actions::path_target(&folder, &folder, true);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Folder(path) => {
                let r = actions::path_target(&path, &self.settings.project_folder, true);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::File(path) => {
                let r = actions::path_target(&path, &self.settings.project_folder, false);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Website(url) => {
                let r = actions::website(&url);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Settings => {
                let r = actions::open(std::ffi::OsStr::new("ms-settings:"))
                    .map(|_| "Opened Windows Settings".into());
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::SettingsPage(page) => {
                let r = actions::settings_page(&page);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Screen => {
                self.screen();
                succeeded = true;
            }
            Proposal::Scroll(down) => {
                self.return_to_external_window();
                let target = win::window_outer_rect(self.previous_window as *mut std::ffi::c_void)
                    .filter(|r| r.w > 0 && r.h > 0)
                    .map(|r| (r.x + r.w / 2, r.y + r.h / 2));
                let r = actions::scroll(down, target);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Focus(name) => {
                let r = actions::focus_window(&name);
                succeeded = r.is_ok();
                if succeeded {
                    self.last_target = Some(name.clone());
                }
                self.report(r);
            }
            Proposal::Undo => match self.undo_stack.pop() {
                Some(UndoOp::Closed(name)) => {
                    let r = actions::open_application(&name);
                    succeeded = r.is_ok();
                    if succeeded {
                        self.push_undo(UndoOp::Opened(name));
                    }
                    self.report(r);
                }
                Some(UndoOp::Opened(name)) => {
                    let r = actions::close_application(&name);
                    succeeded = r.is_ok();
                    if succeeded {
                        self.push_undo(UndoOp::Closed(name));
                    }
                    self.report(r);
                }
                None => self.status = "Nothing to undo yet".into(),
            },
            Proposal::Reopen(name) => {
                let key = name.trim().to_lowercase();
                let matched = self.undo_stack.iter().rposition(|op| match op {
                    UndoOp::Closed(n) => {
                        let n = n.trim().to_lowercase();
                        n == key || n.contains(&key) || key.contains(&n)
                    }
                    UndoOp::Opened(_) => false,
                });
                let target = match matched {
                    Some(i) => match self.undo_stack.remove(i) {
                        UndoOp::Closed(n) => n,
                        UndoOp::Opened(_) => name.clone(),
                    },
                    None => name.clone(),
                };
                let r = actions::open_application(&target);
                succeeded = r.is_ok();
                if succeeded {
                    self.push_undo(UndoOp::Opened(target));
                }
                self.report(r);
            }
            Proposal::Volume(action) => {
                let r = actions::volume(&action);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Media(action) => {
                let r = actions::media(&action);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Lock => {
                let r = actions::lock_pc();
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Copy => {
                let r = actions::copy_selection();
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Paste => {
                let r = actions::paste_clipboard();
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::Remind { seconds, text } => {
                self.reminders.push(Reminder {
                    due: Instant::now() + Duration::from_secs(seconds),
                    text: text.clone(),
                });
                succeeded = true;
                self.status = format!(
                    "Reminder set for {}: {text}",
                    cactus::format_duration(seconds)
                );
            }
            Proposal::RunRoutine(name) => match self.memory.find_sequence(&name) {
                Some((key, steps)) if !steps.is_empty() => {
                    self.routine_running = Some(key.clone());
                    self.routine_queue = steps.into_iter().collect();
                    succeeded = true;
                    self.status = format!("Running routine “{key}”…");
                }
                _ => {
                    self.status = format!(
                        "No saved routine named “{name}”. Add one in the Workspace tab."
                    );
                }
            },
            Proposal::PlayMusic(query) => {
                let service = actions::MusicService::parse(&self.settings.music_service);
                let r = actions::play_music(&query, service);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::FillForm { overwrite } => {
                let r = actions::fill_form(&self.profile, overwrite);
                succeeded = r.is_ok();
                self.report(r);
            }
            Proposal::ProfileUpdate { field, value } => match value {
                Some(value) => match self.profile.set(&field, &value) {
                    Ok(canonical) => {
                        self.save_profile();
                        succeeded = true;
                        let stored = self.profile.resolved(&canonical).unwrap_or_default();
                        self.status = format!(
                            "Saved {canonical} in the personal profile ({})",
                            Profile::mask(&stored)
                        );
                    }
                    Err(e) => self.status = e,
                },
                None => {
                    let canonical = crate::profile::canonical_field(&field);
                    match self.profile.remove(&field) {
                        Some(name) => {
                            self.save_profile();
                            succeeded = true;
                            self.status = format!("Removed {name} from the personal profile");
                        }
                        None => {
                            self.status = match canonical {
                                Some(name) => format!("No {name} saved in the personal profile"),
                                None => format!("No profile field named “{field}”"),
                            };
                        }
                    }
                }
            },
            Proposal::Search(query) => {
                let tx = self.tx.clone();
                let root = PathBuf::from(&self.settings.project_folder);
                self.busy = true;
                self.status = "Searching project filenames…".into();
                std::thread::spawn(move || {
                    let _ = tx.send(Event::Search(actions::search_project(&root, &query)));
                });
                succeeded = true;
            }
        }
        if succeeded {
            self.record_successful_routine(&snapshot);
            self.observe_usage(&snapshot);
        }
        if let Some(entry) = history_index.and_then(|i| self.history.get_mut(i)) {
            entry.success = succeeded;
            entry.outcome = if self.status.trim().is_empty() {
                if succeeded { "Done".into() } else { "Failed".into() }
            } else {
                self.status.clone()
            };
        }
        if self.settings.sounds_enabled {
            system::beep(if succeeded {
                system::Beep::Done
            } else {
                system::Beep::Error
            });
        }
        if self.settings.toasts_enabled && self.compact && succeeded {
            system::toast("NeedleDive", &self.status);
        }
        let reply = self.status.clone();
        self.say(&reply);
        self.advance_routine();
    }
    fn push_undo(&mut self, op: UndoOp) {
        if self.undo_stack.len() >= 20 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(op);
    }
    fn confirm(&mut self, p: Pending) {
        match p {
            Pending::Action(action) => self.execute(action),
            Pending::SaveFile(path, content) => {
                self.status = match fs::write(&path, content) {
                    Ok(_) => format!("Saved {}", path.display()),
                    Err(e) => e.to_string(),
                };
            }
            Pending::ImportMemory(other) => {
                for f in other.facts {
                    self.memory
                        .add_with_category(&f.project, &f.text, &f.source, &f.category);
                }
                for (k, n) in other.routines {
                    let v = self.memory.routines.entry(k).or_default();
                    *v = (*v).max(n);
                }
                for (k, v) in other.routine_actions {
                    self.memory.routine_actions.entry(k).or_insert(v);
                }
                self.memory.consolidate();
                self.save_memory();
            }
            Pending::ImportLearning(other) => {
                self.learning.merge(other);
                self.save_learning();
                self.status = "Learning data merged".into();
            }
        }
    }
    fn orb_area(&self, ctx: &egui::Context, primary: bool) -> Area {
        let rect = if primary {
            win::primary_work_area()
        } else {
            win::work_area_near_window(win::app_window())
        };
        if let Some(rect) = rect {
            return Area::from_px(rect, ctx.pixels_per_point());
        }
        if let Some(size) = ctx.input(|i| i.viewport().monitor_size) {
            return Area {
                x: 0.0,
                y: 0.0,
                w: size.x,
                h: size.y,
            };
        }
        Area {
            x: 0.0,
            y: 0.0,
            w: 1280.0,
            h: 720.0,
        }
    }
    fn corner_position(&self, ctx: &egui::Context, corner: OrbCorner, primary: bool) -> egui::Pos2 {
        self.orb_area(ctx, primary)
            .corner_pos(corner, ORB_WINDOW, ORB_MARGIN)
    }
    fn orb_rect_at(pos: egui::Pos2) -> egui::Rect {
        egui::Rect::from_min_size(pos, egui::vec2(ORB_WINDOW, ORB_WINDOW))
    }
    /// Returns from the orb or background mode to the full window and brings it to the
    /// foreground once the viewport commands have been applied.
    fn show_full(&mut self, ctx: &egui::Context) {
        self.set_compact(ctx, false);
        if !self.compact {
            self.focus_frames = 2;
            ctx.request_repaint();
        }
    }
    /// Quits from any mode. Closes the native window (the same path as the title-bar close
    /// button) so quitting does not depend on egui processing another viewport command, with a
    /// hard deadline in case the event loop is wedged.
    fn request_quit(&mut self, ctx: &egui::Context) {
        if self.quit_pending.is_some() {
            return;
        }
        self.quit_pending = Some(Instant::now());
        if let Some(hwnd) = win::app_window() {
            win::close_window(hwnd);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        ctx.request_repaint();
    }
    fn set_compact(&mut self, ctx: &egui::Context, compact: bool) {
        use egui::{ViewportCommand as Cmd, WindowLevel};
        if compact {
            if self.compact && !self.hidden {
                ctx.send_viewport_cmd(Cmd::Focus);
                return;
            }
            if self.compact && self.hidden {
                // Leave the tray-only background: bring the orb back where it was parked from.
                self.hidden = false;
                if self.orb_rect.is_none() {
                    let pos = self.corner_position(ctx, self.settings.orb_corner, true);
                    self.orb_rect = Some(Self::orb_rect_at(pos));
                }
            } else {
                // Full window → orb: remember the full geometry and snap to the remembered corner.
                self.full_rect = ctx.input(|i| i.viewport().outer_rect);
                let pos = self.corner_position(ctx, self.settings.orb_corner, false);
                self.orb_rect = Some(Self::orb_rect_at(pos));
            }
            let pos = self.orb_rect.map(|r| r.min).unwrap_or(egui::Pos2::ZERO);
            self.compact = true;
            ctx.send_viewport_cmd(Cmd::Visible(true));
            ctx.send_viewport_cmd(Cmd::Decorations(false));
            ctx.send_viewport_cmd(Cmd::Resizable(false));
            ctx.send_viewport_cmd(Cmd::WindowLevel(WindowLevel::AlwaysOnTop));
            ctx.send_viewport_cmd(Cmd::InnerSize(egui::vec2(ORB_WINDOW, ORB_WINDOW)));
            ctx.send_viewport_cmd(Cmd::OuterPosition(pos));
            ctx.send_viewport_cmd(Cmd::Focus);
            return;
        }
        if !self.compact && !self.hidden {
            ctx.send_viewport_cmd(Cmd::Focus);
            return;
        }
        self.compact = false;
        self.hidden = false;
        ctx.send_viewport_cmd(Cmd::Visible(true));
        ctx.send_viewport_cmd(Cmd::WindowLevel(if self.settings.always_on_top {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }));
        ctx.send_viewport_cmd(Cmd::Decorations(true));
        ctx.send_viewport_cmd(Cmd::Resizable(true));
        if let Some(rect) = self.full_rect {
            ctx.send_viewport_cmd(Cmd::InnerSize(
                (rect.size() - egui::vec2(0.0, 30.0)).max(egui::vec2(640.0, 480.0)),
            ));
            ctx.send_viewport_cmd(Cmd::OuterPosition(rect.min));
        } else {
            let size = egui::vec2(900.0, 650.0);
            let area = self.orb_area(ctx, false);
            let pos = egui::pos2(
                area.x + ((area.w - size.x) * 0.5).max(0.0),
                area.y + ((area.h - size.y) * 0.5).max(0.0),
            );
            ctx.send_viewport_cmd(Cmd::InnerSize(size));
            ctx.send_viewport_cmd(Cmd::OuterPosition(pos));
        }
        ctx.send_viewport_cmd(Cmd::Focus);
    }
    /// Parks the (still visible) window as a 1×1 off-screen surface. eframe only calls `update`
    /// when the window paints, so the window must stay visible for background listening to run.
    fn park_window(&mut self, ctx: &egui::Context) {
        let (x, y) = win::park_position();
        let ppp = ctx.pixels_per_point().max(0.5);
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1.0, 1.0)));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            x as f32 / ppp,
            y as f32 / ppp,
        )));
    }
    fn start_background_listening(&mut self) {
        if self.continuous_active || self.wake_active {
            return;
        }
        if self.settings.continuous_listening {
            self.start_continuous_listening();
        } else if self.settings.wake_word_enabled && !self.settings.wake_word.trim().is_empty() {
            self.start_wake_listening();
        } else {
            self.status =
                "In background · turn on wake-word or continuous listening in Settings".into();
        }
    }
    fn enter_background(&mut self, ctx: &egui::Context) {
        if self.tray.is_none() {
            self.status = "Background mode needs the tray icon, which is unavailable.".into();
            return;
        }
        if self.hidden {
            return;
        }
        if !self.compact {
            self.full_rect = ctx.input(|i| i.viewport().outer_rect);
            let pos = self.corner_position(ctx, self.settings.orb_corner, false);
            self.orb_rect = Some(Self::orb_rect_at(pos));
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Resizable(false));
        }
        self.compact = true;
        self.hidden = true;
        self.park_window(ctx);
        self.start_background_listening();
        ctx.request_repaint();
    }
    fn apply_startup_compact(&mut self, ctx: &egui::Context) {
        use egui::ViewportCommand as Cmd;
        if self.hidden && self.tray.is_none() {
            self.status = "Background mode needs the tray icon; opened the full window.".into();
            self.set_compact(ctx, false);
            return;
        }
        ctx.send_viewport_cmd(Cmd::Decorations(false));
        ctx.send_viewport_cmd(Cmd::Resizable(false));
        let pos = self.corner_position(ctx, self.settings.orb_corner, true);
        self.orb_rect = Some(Self::orb_rect_at(pos));
        if self.hidden {
            self.park_window(ctx);
            self.start_background_listening();
        } else {
            ctx.send_viewport_cmd(Cmd::WindowLevel(egui::WindowLevel::AlwaysOnTop));
            ctx.send_viewport_cmd(Cmd::InnerSize(egui::vec2(ORB_WINDOW, ORB_WINDOW)));
            ctx.send_viewport_cmd(Cmd::OuterPosition(pos));
        }
        ctx.request_repaint();
    }
    /// Keeps the compact window out of the taskbar and Alt+Tab. winit rewrites the extended
    /// window style whenever it applies a viewport flag change, so this is re-checked each frame.
    fn sync_tool_window(&mut self) {
        let Some(hwnd) = win::app_window() else {
            return;
        };
        let exstyle = win::exstyle(hwnd);
        if self.compact {
            if !win::is_tool_window(exstyle) {
                win::make_tool_window(hwnd, exstyle);
            }
            self.tool_window = true;
        } else if self.tool_window {
            win::make_app_window(hwnd, exstyle);
            self.tool_window = false;
        }
    }
    fn snap_orb(&mut self, ctx: &egui::Context) {
        if !self.compact || self.hidden {
            return;
        }
        let ppp = ctx.pixels_per_point().max(0.5);
        // Read the real window rectangle: egui's cached outer_rect can lag behind a native drag.
        let center = win::app_window()
            .and_then(win::window_outer_rect)
            .map(|r| {
                egui::pos2(
                    (r.x as f32 + r.w as f32 * 0.5) / ppp,
                    (r.y as f32 + r.h as f32 * 0.5) / ppp,
                )
            })
            .or_else(|| {
                ctx.input(|i| i.viewport().outer_rect)
                    .map(|r| r.center())
            })
            .or_else(|| self.orb_rect.map(|r| r.center()))
            .unwrap_or(egui::Pos2::ZERO);
        let area = self.orb_area(ctx, false);
        let corner = area.nearest_corner(center);
        let pos = area.corner_pos(corner, ORB_WINDOW, ORB_MARGIN);
        self.orb_rect = Some(Self::orb_rect_at(pos));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
        if self.settings.orb_corner != corner {
            self.settings.orb_corner = corner;
            self.persist_settings();
        }
    }
    fn orb_menu(&mut self, ctx: &egui::Context) {
        use win::{
            MENU_BACKGROUND, MENU_CANCEL_RECORDING, MENU_OPEN, MENU_QUIT, MENU_START_WAKE,
            MENU_STOP_LISTENING,
        };
        let mut entries: Vec<(u32, &str)> = vec![(MENU_OPEN, "Open NeedleDive")];
        if self.tray.is_some() {
            entries.push((MENU_BACKGROUND, "Hide to background"));
        }
        if self.capture.is_some() {
            entries.push((MENU_CANCEL_RECORDING, "Cancel recording"));
        } else if self.wake_active || self.continuous_active {
            entries.push((MENU_STOP_LISTENING, "Stop listening"));
        } else if self.settings.wake_word_enabled && !self.settings.wake_word.trim().is_empty() {
            entries.push((MENU_START_WAKE, "Start wake-word listening"));
        }
        entries.push((0, ""));
        entries.push((MENU_QUIT, "Quit NeedleDive"));
        match win::popup_menu(&entries) {
            Some(MENU_OPEN) => self.show_full(ctx),
            Some(MENU_BACKGROUND) => self.enter_background(ctx),
            Some(MENU_CANCEL_RECORDING) => {
                self.capture = None;
                self.dictating = false;
                self.continuous_active = false;
                self.status = "Recording canceled".into();
            }
            Some(MENU_STOP_LISTENING) => self.stop_wake_listening(),
            Some(MENU_START_WAKE) => self.start_wake_listening(),
            Some(MENU_QUIT) => self.request_quit(ctx),
            _ => {}
        }
    }
    fn orb_state_caption(&self) -> &'static str {
        if self.capture.is_some() {
            "Listening"
        } else if self.busy || self.wake_busy {
            "Working…"
        } else if self.continuous_active {
            "Continuous"
        } else if self.wake_active {
            "Wake word"
        } else {
            "Click to talk"
        }
    }
    fn orb_state_color(&self) -> Color32 {
        if self.capture.is_some() {
            Color32::from_rgb(255, 66, 58)
        } else if self.busy || self.wake_busy {
            Color32::from_rgb(255, 96, 48)
        } else if self.continuous_active {
            Color32::from_rgb(232, 42, 56)
        } else if self.wake_active {
            Color32::from_rgb(255, 46, 70)
        } else {
            theme::ACCENT
        }
    }
    fn paint_orb(
        &self,
        painter: &egui::Painter,
        center: egui::Pos2,
        radius: f32,
        sphere: f32,
        caption: Option<&str>,
        hover: bool,
    ) {
        let state = self.orb_state_color();
        let working = self.busy || self.wake_busy;
        let listening = self.capture.is_some();
        let active = self.continuous_active || self.wake_active;
        // Fully transparent window: only the energy core, wire globe and red vapor are painted.
        theme::orb_energy(
            painter,
            center,
            radius,
            sphere,
            self.started.elapsed().as_secs_f32(),
            state,
            listening,
            working,
            active,
        );
        if hover {
            // A tooltip popup would be clipped by the small orb window, so the status is drawn
            // over the orb itself while the pointer is on it.
            let text: String = self.status.chars().take(64).collect();
            let galley = painter.layout(
                text,
                egui::FontId::proportional(10.5),
                Color32::from_gray(235),
                radius * 2.0 - 14.0,
            );
            let size = galley.size();
            let pill = egui::Rect::from_center_size(
                center,
                egui::vec2((size.x + 14.0).min(radius * 2.0 + 6.0), size.y + 10.0),
            );
            painter.rect_filled(
                pill,
                egui::CornerRadius::same(7),
                Color32::from_rgba_unmultiplied(14, 17, 21, 242),
            );
            painter.rect_stroke(
                pill,
                egui::CornerRadius::same(7),
                egui::Stroke::new(1.0_f32, state.gamma_multiply(0.8)),
                egui::StrokeKind::Inside,
            );
            painter.galley(center - size * 0.5, galley, Color32::from_gray(235));
            return;
        }
        if let Some(caption) = caption {
            let pos = egui::pos2(center.x, center.y + radius + 6.5);
            let font = egui::FontId::proportional(10.5);
            // Dark drop shadow keeps the caption readable over bright wallpapers.
            painter.text(
                pos + egui::vec2(0.0, 1.0),
                egui::Align2::CENTER_CENTER,
                caption,
                font.clone(),
                Color32::from_rgba_unmultiplied(0, 0, 0, 210),
            );
            painter.text(
                pos,
                egui::Align2::CENTER_CENTER,
                caption,
                font,
                Color32::from_rgb(224, 230, 236),
            );
        }
    }
    fn orb_ui(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ORB_WINDOW, ORB_WINDOW),
                    egui::Sense::click_and_drag(),
                );
                if response.clicked() && !self.busy {
                    self.listen();
                }
                if response.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if response.drag_stopped_by(egui::PointerButton::Primary) {
                    self.snap_orb(ctx);
                }
                if response.secondary_clicked() {
                    self.orb_menu(ctx);
                }
                // The orb sits in the middle of the window so the aura has room on every side;
                // the caption sits just under it.
                let center = rect.center();
                let caption = self.orb_state_caption();
                let hover = response.hovered() && !response.dragged();
                let painter = ui.painter_at(rect);
                // The Voice tab's red aura, scaled to this window: it starts at the orb's edge and
                // fades out by the window's edge.
                let strength = self.aura_strength(self.started.elapsed().as_secs_f32());
                painter.add(theme::glow(
                    center,
                    40.0,
                    ORB_WINDOW * 0.5,
                    theme::ACCENT,
                    0.6 * strength,
                ));
                self.paint_orb(&painter, center, 40.0, 80.0, Some(caption), hover);
            });
        ctx.request_repaint_after(Duration::from_millis(33));
    }
    /// Whether the orb is busy: capturing, transcribing or in a background listening loop.
    fn orb_active(&self) -> bool {
        self.capture.is_some()
            || self.busy
            || self.wake_busy
            || self.continuous_active
            || self.wake_active
    }
    /// How strongly the red aura glows, shared by the Voice tab and the floating orb: brighter
    /// while the orb is active, and breathing gently so it reads as energy rather than a halo.
    fn aura_strength(&self, elapsed: f32) -> f32 {
        let active = self.orb_active();
        let level = if self.capture.is_some() || self.busy || self.wake_busy {
            1.0
        } else if active {
            0.6
        } else {
            0.38
        };
        let breathe = 0.85 + 0.15 * (elapsed * if active { 2.4 } else { 1.1 }).sin();
        level * breathe
    }
    fn voice_orb_ui(&mut self, ui: &mut egui::Ui, size: f32, aura: egui::layers::ShapeIdx) {
        let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
        if response.clicked() && !self.busy {
            self.listen();
        }
        let elapsed = self.started.elapsed().as_secs_f32();
        let active = self.orb_active();
        // The orb emits a red aura into the glass behind it.
        let strength = self.aura_strength(elapsed);
        ui.painter().set(
            aura,
            egui::Shape::Vec(vec![
                theme::aura(rect.center(), size * 1.6, theme::ACCENT, 0.40 * strength),
                theme::aura(rect.center(), size * 0.85, theme::ACCENT_HOT, 0.34 * strength),
            ]),
        );
        let painter = ui.painter_at(rect);
        theme::dial(&painter, rect.center(), size * 0.47, elapsed, active);
        self.paint_orb(&painter, rect.center(), size * 0.40, size * 0.76, None, false);
    }
    fn autonomy_label(&self) -> &'static str {
        match self.settings.autonomy {
            0 => "Manual",
            1 => "Auto",
            _ => "Full",
        }
    }
    fn setup_ui(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.heading(
                RichText::new("Welcome to NeedleDive")
                    .size(28.0)
                    .strong()
                    .color(theme::ACCENT_HOT),
            );
            ui.add_space(8.0);
            ui.label("Speech (Whistle), commands (Needle), Windows UI Automation, and OCR work without any extra download.");
            ui.add_space(16.0);
            theme::plate(ui, |ui| {
                ui.set_max_width(540.0);
                ui.label(RichText::new("Optional visual model (VLM)").strong());
                ui.label("Default: Qwen2.5-VL-3B-Instruct Q4_K_M (~1.93 GB model + ~806 MB projector + llama-mtmd-cli runner).");
                let probe_cfg = vlm::VlmConfig {
                    preset: vlm::VlmPreset::Qwen25Vl3b,
                    ..self.settings.vlm.clone()
                };
                let status = vlm::inspect(&self.root, &probe_cfg);
                ui.small(&status.summary);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if status.ready {
                        if ui.button("Use detected VLM & continue").clicked() {
                            self.settings.vlm.preset = vlm::VlmPreset::Qwen25Vl3b;
                            self.settings.setup_done = true;
                            self.save_settings();
                        }
                    } else if ui
                        .add_enabled(
                            !self.vlm_setup_busy,
                            egui::Button::new(if self.vlm_setup_busy {
                                "Downloading VLM bundle…"
                            } else {
                                "Download optional VLM"
                            }),
                        )
                        .clicked()
                    {
                        let root = self.root.clone();
                        let tx = self.tx.clone();
                        self.vlm_setup_busy = true;
                        self.status = "Downloading optional VLM bundle…".into();
                        std::thread::spawn(move || {
                            let _ = tx.send(Event::VlmSetup(vlm::download_bundle(
                                &root,
                                vlm::VlmPreset::Qwen25Vl3b,
                            )));
                        });
                    }
                    if ui
                        .add_enabled(!self.vlm_setup_busy, egui::Button::new("Skip for now"))
                        .clicked()
                    {
                        self.settings.vlm.preset = vlm::VlmPreset::Off;
                        self.settings.setup_done = true;
                        self.save_settings();
                    }
                });
                ui.small("You can enable, change, or skip the VLM anytime in Settings.");
            });
        });
    }
    fn voice_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Reserved first so the orb's aura is painted behind everything else in this tab.
        let aura = ui.painter().add(egui::Shape::Noop);
        ui.vertical_centered(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.transcript)
                    .font(egui::FontId::proportional(20.0))
                    .desired_width(640.0)
                    .hint_text("Transcript appears here — edit it if words were misheard"),
            );
            if !self.heard.is_empty() && self.heard != self.transcript {
                ui.small(format!("Microphone heard: {}", self.heard));
            }
            if let Some(timing) = &self.last_timing {
                ui.small(voice_log::summary(timing));
            }
            let can_reinterpret = !self.transcript.trim().is_empty()
                && !self.busy
                && self.capture.is_none()
                && self.pending.is_none();
            if ui
                .add_enabled(
                    can_reinterpret,
                    egui::Button::new("Re-interpret corrected text"),
                )
                .on_hover_text(
                    "Correct the transcript above and re-interpret it. When it differs from what the microphone heard, NeedleDive remembers the correction for next time.",
                )
                .clicked()
            {
                let heard = self.heard.clone();
                let edited = self.transcript.clone();
                self.learn_from_correction(&heard, &edited);
                let understood = self.understand_typed(&edited);
                self.interpret(understood);
            }
            self.voice_orb_ui(ui, 176.0, aura);
            ui.label(if self.capture.is_some() {
                if self.continuous_active {
                    "Continuous listening · stops after a pause, resumes automatically"
                } else if self.settings.auto_stop {
                    "Listening · stops after a pause"
                } else {
                    "Listening · click orb to send"
                }
            } else if self.continuous_active {
                "Continuous listening active"
            } else if self.wake_active {
                "Wake-word listening active"
            } else {
                "Click orb to speak"
            });
            if self.capture.is_some() && ui.button("Cancel recording").clicked() {
                self.capture = None;
                self.dictating = false;
                self.continuous_active = false;
                self.status = "Recording canceled".into();
            } else if self.continuous_active {
                ui.small("Say a command or “stop listening” to pause");
                if ui.button("Stop listening").clicked() {
                    self.stop_wake_listening();
                }
            } else if self.wake_active {
                ui.small(format!(
                    "Say “{}” or “{} open Calculator”",
                    self.settings.wake_word.trim(),
                    self.settings.wake_word.trim()
                ));
                if ui.button("Stop listening").clicked() {
                    self.stop_wake_listening();
                }
            } else if !self.busy {
                ui.horizontal(|ui| {
                    if self.settings.wake_word_enabled
                        && ui.button("Start wake-word listening").clicked()
                    {
                        self.start_wake_listening();
                    }
                    if self.settings.continuous_listening
                        && ui.button("Start continuous listening").clicked()
                    {
                        self.start_continuous_listening();
                    }
                });
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.command)
                    .desired_width(260.0)
                    .hint_text("Type a command…"),
            );
            if ui
                .add_enabled(
                    !self.busy && self.capture.is_none(),
                    egui::Button::new("Interpret"),
                )
                .clicked()
            {
                let typed = self.command.clone();
                let understood = self.understand_typed(&typed);
                self.interpret(understood);
            }
            if ui
                .add_enabled(
                    !self.busy
                        && self.capture.is_none()
                        && self.pending.is_none()
                        && self.test_capture.is_none(),
                    egui::Button::new("Dictate into focused app"),
                )
                .on_hover_text("Speak and the transcript is typed into the window that has focus. The hotkey does the same when dictation mode is on.")
                .clicked()
            {
                self.dictating = true;
                self.listen();
                if self.capture.is_none() {
                    self.dictating = false;
                }
            }
            if ui
                .add_enabled(
                    !self.busy
                        && self.capture.is_none()
                        && self.pending.is_none()
                        && self.test_capture.is_none(),
                    egui::Button::new("Fill the form"),
                )
                .on_hover_text("Fill matching fields in the active window from the personal profile in the Memory tab. Existing text is kept unless you say “fill the form overwrite”.")
                .clicked()
            {
                self.proposal(Some(Proposal::FillForm { overwrite: false }));
            }
        });
        ui.label("Try “open Calculator”, “play Shape of You”, “remember my email is …”, “fill the form”, “type … into the box” or “remind me in 10 minutes to stretch”");
        if !self.history.is_empty() {
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new("Command history").strong());
                if ui.small_button("Clear history").clicked() {
                    self.history.clear();
                    self.history_index = None;
                }
            });
            let mut rerun: Option<usize> = None;
            egui::ScrollArea::vertical()
                .id_salt("command_history")
                .max_height(200.0)
                .show(ui, |ui| {
                    for (i, entry) in self.history.iter().enumerate().rev() {
                        ui.horizontal(|ui| {
                            let said: String = entry.transcript.chars().take(40).collect();
                            let action = if entry.label.is_empty() {
                                "no action"
                            } else {
                                entry.label.as_str()
                            };
                            let action: String = action.chars().take(48).collect();
                            let outcome: String = if entry.outcome.is_empty() {
                                "…".into()
                            } else {
                                entry.outcome.chars().take(60).collect()
                            };
                            let line = format!("“{said}” → {action} → {outcome}");
                            let color = if entry.outcome.is_empty() {
                                Color32::GRAY
                            } else if entry.success {
                                Color32::from_rgb(140, 220, 160)
                            } else {
                                Color32::from_rgb(240, 150, 150)
                            };
                            ui.label(RichText::new(line).color(color));
                            if ui.small_button("Re-run").clicked() {
                                rerun = Some(i);
                            }
                        });
                    }
                });
            if let Some(i) = rerun {
                if self.busy || self.pending.is_some() || self.capture.is_some() {
                    self.status = "Finish the current command before re-running history.".into();
                } else if let Some(entry) = self.history.get(i).cloned() {
                    self.transcript = entry.transcript.clone();
                    self.heard.clear();
                    match entry.proposal {
                        Some(p) => self.proposal(Some(p)),
                        None => self.interpret(entry.transcript),
                    }
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(33));
    }
    fn workspace_ui(&mut self, ui: &mut egui::Ui) {
        ui.label("Project");
        ui.text_edit_singleline(&mut self.settings.project);
        ui.label("Project folder");
        ui.text_edit_singleline(&mut self.settings.project_folder);
        if !self.search_results.is_empty() {
            ui.collapsing("Project search results", |ui| {
                for path in &self.search_results {
                    ui.label(path);
                }
            });
            if ui.button("Clear search results").clicked() {
                self.search_results.clear();
            }
        }
        if ui.button("Read project architecture documents").clicked() {
            let root = PathBuf::from(&self.settings.project_folder);
            let mut context = String::new();
            for relative in [
                "AGENTS.md",
                "README.md",
                "docs/ARCHITECTURE.md",
                "docs/DECISIONS.md",
            ] {
                let path = root.join(relative);
                if let Ok(text) = fs::read_to_string(&path) {
                    context.push_str(&format!("\n--- {relative} ---\n"));
                    context.extend(text.chars().take(4000));
                }
            }
            self.project_text = context;
            self.status = if self.project_text.is_empty() {
                "No matching project documents found".into()
            } else {
                "Project documents loaded for this session".into()
            };
        }
        if !self.project_text.is_empty() {
            ui.collapsing("Loaded project context", |ui| {
                ui.label(&self.project_text);
            });
            if ui
                .add_enabled(
                    !self.busy,
                    egui::Button::new("Suggest memory from project docs"),
                )
                .clicked()
            {
                let cactus = self.cactus();
                let tx = self.tx.clone();
                let text: String = self.project_text.chars().take(8000).collect();
                self.busy = true;
                self.status = "Reviewing project documents for a candidate fact…".into();
                std::thread::spawn(move || {
                    let prompt = format!("Remember this project architecture information: {text}");
                    let _ = tx.send(Event::Suggestion(cactus.propose(
                        &prompt,
                        "Extract one concise architecture fact from the provided text.",
                    )));
                });
            }
            if ui.button("Clear project context").clicked() {
                self.project_text.clear();
            }
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.busy && self.capture.is_none(),
                    egui::Button::new("Read primary screen in 3 seconds"),
                )
                .clicked()
            {
                self.screen();
            }
            if ui
                .add_enabled(
                    !self.busy && self.capture.is_none(),
                    egui::Button::new("Inspect active window UI"),
                )
                .clicked()
            {
                let tx = self.tx.clone();
                self.busy = true;
                self.status = "Inspecting active window elements via UI Automation…".into();
                std::thread::spawn(move || {
                    let _ = tx.send(Event::Screen(actions::list_ui_elements()));
                });
            }
            if self.settings.vlm.preset != vlm::VlmPreset::Off
                && ui
                    .add_enabled(
                        !self.busy && self.capture.is_none(),
                        egui::Button::new("Describe screen (VLM)"),
                    )
                    .clicked()
            {
                let root = self.root.clone();
                let cfg = self.settings.vlm.clone();
                let tx = self.tx.clone();
                self.busy = true;
                self.status = "Running optional VLM screen description…".into();
                std::thread::spawn(move || {
                    let _ = tx.send(Event::Screen(vlm::describe_screen(
                        &root,
                        &cfg,
                        "Describe the visible screen layout and main controls concisely.",
                    )));
                });
            }
        });
        ui.label(
            "Screen text stays in this session. Switch to the target window during the countdown.",
        );
        ui.add(
            egui::TextEdit::multiline(&mut self.screen_text)
                .desired_rows(7)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.busy && !self.screen_text.is_empty(),
                    egui::Button::new("Suggest architecture memory"),
                )
                .clicked()
            {
                let cactus = self.cactus();
                let tx = self.tx.clone();
                let text: String = self.screen_text.chars().take(4000).collect();
                self.busy = true;
                self.status = "Reviewing screen text for a candidate fact…".into();
                std::thread::spawn(move || {
                    let prompt = format!("Remember this project architecture information: {text}");
                    let _ = tx.send(Event::Suggestion(cactus.propose(
                        &prompt,
                        "Extract one concise architecture fact from the provided text.",
                    )));
                });
            }
            if ui.button("Clear screen text").clicked() {
                self.screen_text.clear();
            }
        });
        ui.separator();
        ui.label("Project file editor · enter a full path to an existing text file");
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.file_path);
            if ui.button("Open file").clicked() {
                let path = PathBuf::from(&self.file_path);
                match fs::metadata(&path).and_then(|m| {
                    if m.len() > 1_048_576 {
                        Err(std::io::Error::other("File exceeds 1 MB"))
                    } else {
                        fs::read_to_string(&path)
                    }
                }) {
                    Ok(text) => {
                        self.editor = text;
                        self.loaded_file = Some(path);
                        self.status = "File loaded".into();
                    }
                    Err(e) => self.status = e.to_string(),
                }
            }
        });
        if let Some(path) = &self.loaded_file {
            ui.label(format!("Editing {}", path.display()));
            ui.add(
                egui::TextEdit::multiline(&mut self.editor)
                    .code_editor()
                    .desired_rows(12)
                    .desired_width(f32::INFINITY),
            );
            if ui.button("Review save").clicked() {
                self.pending = Some(Pending::SaveFile(path.clone(), self.editor.clone()));
            }
        }
        theme::section(ui, "Multi-step routines");
        ui.small("Each line is a command run in order, e.g. “open project” then “open file README.md”. Run a saved routine by saying “run routine <name>” or with the Run button. Risky steps still follow your autonomy setting.");
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut self.routine_name);
        });
        ui.add(
            egui::TextEdit::multiline(&mut self.routine_steps)
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .hint_text("One command per line"),
        );
        ui.horizontal(|ui| {
            if ui.button("Save routine").clicked() {
                let steps: Vec<String> = self
                    .routine_steps
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(str::to_owned)
                    .collect();
                if self.memory.save_sequence(&self.routine_name, &steps) {
                    self.save_memory();
                    self.status = format!("Routine “{}” saved", self.routine_name.trim());
                } else {
                    self.status = "Enter a routine name (not starting with “run ”) and at least one step (max 12 steps, 300 characters each).".into();
                }
            }
            if ui.button("Remove routine").clicked() {
                if self.memory.remove_sequence(&self.routine_name) {
                    self.save_memory();
                    self.status = format!("Routine “{}” removed", self.routine_name.trim());
                } else {
                    self.status = "No saved routine with that name.".into();
                }
            }
        });
        let names: Vec<String> = self.memory.sequences.keys().cloned().collect();
        if names.is_empty() {
            ui.small("No routines saved yet.");
        } else {
            ui.label("Saved routines");
            let mut run: Option<String> = None;
            let mut load: Option<(String, String)> = None;
            for name in &names {
                let steps = self.memory.sequences.get(name).cloned().unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{name} · {} step{}",
                        steps.len(),
                        if steps.len() == 1 { "" } else { "s" }
                    ));
                    if ui.small_button("Run").clicked() {
                        run = Some(name.clone());
                    }
                    if ui.small_button("Edit").clicked() {
                        load = Some((name.clone(), steps.join("\n")));
                    }
                });
            }
            if let Some((name, steps)) = load {
                self.routine_name = name;
                self.routine_steps = steps;
            }
            if let Some(name) = run {
                if self.busy || self.pending.is_some() {
                    self.status = "Finish the current command before running a routine.".into();
                } else {
                    self.transcript = format!("run routine {name}");
                    self.heard.clear();
                    self.proposal(Some(Proposal::RunRoutine(name)));
                }
            }
        }
    }
    fn memory_ui(&mut self, ui: &mut egui::Ui) {
        ui.label("Project");
        ui.text_edit_singleline(&mut self.settings.project);
        let proj_count = self.memory.fact_count_for(&self.settings.project);
        let size_kb = self.memory.size_bytes() as f64 / 1024.0;
        ui.small(format!(
            "{} facts total ({} in current project) · {:.1} KB / {} MB",
            self.memory.facts.len(),
            proj_count,
            size_kb,
            self.memory.limit_mb
        ));
        theme::section(ui, "Personal profile");
        ui.small("Stored locally in data/profile.json and only typed into forms when you ask to fill one. Say “remember my email is …”. Values are never sent to the model or added to learned vocabulary.");
        let keys = self.profile.ordered_keys();
        let mut save_profile = false;
        let mut remove_profile: Option<String> = None;
        for key in &keys {
            ui.horizontal(|ui| {
                ui.label(format!("{key}:"));
                if let Some(value) = self.profile.fields.get_mut(key) {
                    if ui.text_edit_singleline(value).changed() {
                        save_profile = true;
                    }
                }
                if ui.small_button("Remove").clicked() {
                    remove_profile = Some(key.clone());
                }
            });
        }
        if save_profile {
            self.save_profile();
        }
        if let Some(key) = remove_profile {
            self.profile.fields.remove(&key);
            self.save_profile();
            self.status = format!("Removed {key} from the personal profile");
        }
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.profile_new_field)
                    .hint_text("Field (e.g. email, phone, address)")
                    .desired_width(190.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.profile_new_value)
                    .hint_text("Value")
                    .desired_width(240.0),
            );
            if ui.button("Set").clicked() {
                match self
                    .profile
                    .set(&self.profile_new_field, &self.profile_new_value)
                {
                    Ok(canonical) => {
                        self.profile_new_field.clear();
                        self.profile_new_value.clear();
                        self.save_profile();
                        self.status = format!("Saved {canonical} in the personal profile");
                    }
                    Err(e) => self.status = e,
                }
            }
        });
        ui.separator();
        ui.label("Write a concise fact to remember");
        ui.horizontal(|ui| {
            ui.label("Category");
            egui::ComboBox::from_id_salt("fact_category")
                .selected_text(&self.fact_category)
                .show_ui(ui, |ui| {
                    for cat in crate::memory::CATEGORIES {
                        ui.selectable_value(&mut self.fact_category, (*cat).to_owned(), *cat);
                    }
                });
        });
        ui.add(
            egui::TextEdit::multiline(&mut self.fact)
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        if ui.button("Save reviewed fact").clicked() {
            if self.memory.add_with_category(
                &self.settings.project,
                &self.fact,
                "manual",
                &self.fact_category,
            ) {
                self.fact.clear();
                if self.save_memory() {
                    self.status = "Fact saved to project memory".into();
                }
            } else {
                self.status = "Empty, duplicate or over 2,000 characters.".into();
            }
        }
        ui.horizontal(|ui| {
            if ui.button("Consolidate & compact").clicked() {
                let report = self.memory.consolidate();
                self.save_memory();
                self.status = format!(
                    "Consolidated: removed {} duplicates, {} subsumed · {} facts remaining",
                    report.removed_duplicates, report.removed_subsumed, report.total_remaining
                );
            }
            if ui.button("Save memory settings").clicked() && self.save_memory() {
                self.status = "Memory saved".into();
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.memory_current_only, "Current project only");
            ui.text_edit_singleline(&mut self.memory_filter)
                .on_hover_text("Filter facts");
        });
        let proj_filter = self.settings.project.trim().to_lowercase();
        let text_filter = self.memory_filter.trim().to_lowercase();
        let mut remove = None;
        for (i, f) in self.memory.facts.iter().enumerate() {
            if self.memory_current_only && f.project.trim().to_lowercase() != proj_filter {
                continue;
            }
            if !text_filter.is_empty()
                && !f.text.to_lowercase().contains(&text_filter)
                && !f.category.to_lowercase().contains(&text_filter)
                && !f.project.to_lowercase().contains(&text_filter)
            {
                continue;
            }
            ui.horizontal(|ui| {
                ui.label(format!("{} [{}] · {}", f.project, f.category, f.text));
                if ui.small_button("Remove").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.memory.facts.remove(i);
            self.save_memory();
        }
        ui.separator();
        ui.label("Successful routines (opt-in counts)");
        for (name, count) in &self.memory.routines {
            ui.label(format!("{count} × {}", name.replace('\n', " · ")));
        }
        if ui.button("Clear routine counts").clicked() {
            self.memory.routines.clear();
            self.memory.routine_actions.clear();
            self.save_memory();
        }
        ui.separator();
        ui.label("Portable memory JSON path");
        ui.text_edit_singleline(&mut self.exchange_path);
        ui.horizontal(|ui| {
            if ui.button("Export").clicked() {
                self.status = match serde_json::to_vec_pretty(&self.memory)
                    .map_err(|e| e.to_string())
                    .and_then(|b| fs::write(&self.exchange_path, b).map_err(|e| e.to_string()))
                {
                    Ok(_) => "Memory exported".into(),
                    Err(e) => e,
                };
            }
            if ui.button("Review import").clicked() {
                match fs::read(&self.exchange_path)
                    .map_err(|e| e.to_string())
                    .and_then(|b| serde_json::from_slice::<Memory>(&b).map_err(|e| e.to_string()))
                {
                    Ok(m) => self.pending = Some(Pending::ImportMemory(m)),
                    Err(e) => self.status = e,
                }
            }
        });
    }
    fn settings_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.collapsing("Windows application catalog", |ui| {
            ui.label("Launchable apps from the Start menu and registered application paths.");
            if ui
                .add_enabled(!self.apps_busy, egui::Button::new("Refresh installed apps"))
                .clicked()
            {
                self.apps_busy = true;
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Event::Apps(actions::refresh_apps()));
                });
            }
            ui.text_edit_singleline(&mut self.app_filter)
                .on_hover_text("Filter app names");
            let filter = self.app_filter.to_lowercase();
            ui.label(format!("{} catalog entries", self.installed_apps.len()));
            egui::ScrollArea::vertical()
                .max_height(160.0)
                .show(ui, |ui| {
                    for name in self
                        .installed_apps
                        .iter()
                        .filter(|n| n.to_lowercase().contains(&filter))
                    {
                        ui.label(name);
                    }
                });
        });
        theme::section(ui, "Microphone");
        let devices = self.input_devices.clone();
        ui.horizontal(|ui| {
            let selected = if self.settings.input_device.trim().is_empty() {
                "System default".to_owned()
            } else {
                self.settings.input_device.clone()
            };
            egui::ComboBox::from_id_salt("input_device")
                .selected_text(selected)
                .width(260.0)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            self.settings.input_device.trim().is_empty(),
                            "System default",
                        )
                        .clicked()
                    {
                        self.settings.input_device.clear();
                        self.persist_settings();
                    }
                    for name in &devices {
                        if ui
                            .selectable_label(self.settings.input_device == *name, name)
                            .clicked()
                        {
                            self.settings.input_device = name.clone();
                            self.persist_settings();
                        }
                    }
                });
            if ui.button("Refresh list").clicked() {
                self.input_devices = audio::input_devices();
                self.status = format!("Found {} microphone input(s)", self.input_devices.len());
            }
        });
        if !self.settings.input_device.trim().is_empty()
            && !self.input_devices.iter().any(|d| d == &self.settings.input_device)
        {
            ui.small(format!(
                "Saved microphone “{}” is not connected right now; start listening again after connecting it or pick another device.",
                self.settings.input_device
            ));
        }
        let level = self
            .test_capture
            .as_ref()
            .or(self.capture.as_ref())
            .map(|c| c.level())
            .unwrap_or(0.0);
        ui.horizontal(|ui| {
            ui.label("Input level");
            ui.add(
                egui::ProgressBar::new(level.clamp(0.0, 1.0))
                    .desired_width(240.0)
                    .text(format!("{:.0}%", level * 100.0)),
            );
        });
        ui.horizontal(|ui| {
            if ui
                .button(if self.test_capture.is_some() {
                    "Stop microphone test"
                } else {
                    "Test microphone: say a phrase"
                })
                .clicked()
            {
                self.start_test_mic();
            }
            if !self.test_result.is_empty() {
                ui.small(&self.test_result);
            }
        });
        theme::section(ui, "Autonomy");
        ui.radio_value(
            &mut self.settings.autonomy,
            0,
            "Manual · confirm every action",
        );
        ui.radio_value(
            &mut self.settings.autonomy,
            1,
            "Auto · routine actions run directly",
        );
        ui.radio_value(
            &mut self.settings.autonomy,
            2,
            "Full · requested actions within available tools",
        );
        ui.label("Full runs supported requested actions directly. Editor saves and imports still use their own review.");
        ui.checkbox(
            &mut self.settings.auto_stop,
            "Stop recording automatically after a pause",
        );
        ui.add(
            egui::Slider::new(&mut self.settings.endpoint_threshold, 0.004..=0.05)
                .text("Speech energy threshold"),
        );
        ui.add(
            egui::Slider::new(&mut self.settings.endpoint_silence_ms, 500..=2500)
                .text("Pause before stopping (ms)"),
        );
        ui.horizontal(|ui| {
            ui.label("Speech language");
            let current = self.settings.speech_language.trim().to_lowercase();
            let label = SPEECH_LANGUAGES
                .iter()
                .find(|(code, _)| *code == current)
                .map(|(_, name)| *name)
                .unwrap_or("Custom");
            egui::ComboBox::from_id_salt("speech_language_preset")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    for (code, name) in SPEECH_LANGUAGES {
                        if ui.selectable_label(current == *code, *name).clicked() {
                            self.settings.speech_language = (*code).to_owned();
                            self.persist_settings();
                        }
                    }
                });
            ui.text_edit_singleline(&mut self.settings.speech_language)
                .on_hover_text("Language code passed to the speech model, e.g. en. Leave blank to auto-detect.");
        });
        ui.small("Pick a preset or type a language code. Leave blank to auto-detect.");
        ui.separator();
        let cont_toggled = ui.checkbox(
            &mut self.settings.continuous_listening,
            "Continuous listening (keep listening after each command)",
        );
        if cont_toggled.changed() && !self.settings.continuous_listening && self.continuous_active {
            self.continuous_active = false;
            self.status = "Continuous listening stopped".into();
        }
        if self.settings.continuous_listening {
            if self.continuous_active {
                if ui.button("Stop continuous listening").clicked() {
                    self.stop_wake_listening();
                }
            } else if ui.button("Start continuous listening").clicked() {
                self.start_continuous_listening();
            }
        }
        ui.label(
            "When enabled, NeedleDive keeps listening after each command without repeating the wake phrase. Say “stop listening” or click Stop listening to pause.",
        );
        ui.separator();
        let wake_toggled = ui.checkbox(
            &mut self.settings.wake_word_enabled,
            "Enable opt-in wake-word listening",
        );
        if wake_toggled.changed() && !self.settings.wake_word_enabled && self.wake_active {
            self.stop_wake_listening();
        }
        ui.horizontal(|ui| {
            ui.label("Wake phrase");
            ui.text_edit_singleline(&mut self.settings.wake_word);
        });
        if self.settings.wake_word_enabled {
            if self.wake_active {
                if ui.button("Stop wake-word listening").clicked() {
                    self.stop_wake_listening();
                }
            } else if ui.button("Start wake-word listening").clicked() {
                self.start_wake_listening();
            }
        }
        ui.label(
            "Wake-word listening stays off unless enabled and started. A visible status and Stop control are shown whenever active.",
        );
        theme::section(ui, "Global push-to-talk hotkey");
        if ui
            .checkbox(
                &mut self.settings.hotkey_enabled,
                "Enable global push-to-talk hotkey",
            )
            .changed()
        {
            self.sync_hotkey();
            self.persist_settings();
        }
        ui.horizontal(|ui| {
            ui.label("Hotkey");
            let mut chosen: Option<String> = None;
            let current = if self.settings.hotkey.trim().is_empty() {
                "Off".to_owned()
            } else {
                self.settings.hotkey.trim().to_owned()
            };
            egui::ComboBox::from_id_salt("hotkey_preset")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for preset in HOTKEY_PRESETS {
                        if ui
                            .selectable_label(self.settings.hotkey == *preset, *preset)
                            .clicked()
                        {
                            chosen = Some((*preset).to_owned());
                        }
                    }
                });
            if let Some(preset) = chosen {
                self.settings.hotkey = preset;
                self.sync_hotkey();
                self.persist_settings();
            }
            if ui
                .text_edit_singleline(&mut self.settings.hotkey)
                .changed()
                && self.settings.hotkey_enabled
            {
                self.sync_hotkey();
                self.persist_settings();
            }
        });
        ui.small("Press the hotkey in any app to start and stop recording. Combinations use Ctrl, Alt, Shift plus Space, a letter/digit, CapsLock or F1–F12 (e.g. Ctrl+Alt+Space or Ctrl+Shift+F9).");
        if ui
            .checkbox(
                &mut self.settings.dictation_mode,
                "Hotkey dictates into the focused window",
            )
            .changed()
        {
            self.persist_settings();
        }
        ui.small("When on, the hotkey transcribes your speech and types it into whatever window has focus instead of interpreting a command.");
        ui.separator();
        ui.checkbox(
            &mut self.settings.learn_routines,
            "Learn repeated successful commands for faster matching",
        );
        ui.separator();
        ui.label("Learning from daily usage");
        if ui
            .checkbox(
                &mut self.learning.enabled,
                "Learn from daily usage (speech hints & corrections)",
            )
            .changed()
        {
            self.save_learning();
        }
        ui.small(
            "Successful commands add words to the speech hints. When the transcript differs from what was heard (or you edit it and re-interpret), NeedleDive remembers the correction and applies it next time.",
        );
        ui.label(format!(
            "{} learned words · {} learned corrections",
            self.learning.vocabulary.len(),
            self.learning.corrections.len()
        ));
        let mut remove_correction = None;
        let mut remove_term = None;
        if !self.learning.corrections.is_empty() {
            let mut order: Vec<usize> = (0..self.learning.corrections.len()).collect();
            order.sort_by_key(|&i| {
                (
                    std::cmp::Reverse(self.learning.corrections[i].count),
                    std::cmp::Reverse(self.learning.corrections[i].updated),
                )
            });
            ui.label("Learned corrections (what was heard, then what you meant)");
            egui::ScrollArea::vertical()
                .id_salt("learned_corrections")
                .max_height(120.0)
                .show(ui, |ui| {
                    for i in order {
                        let c = &self.learning.corrections[i];
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "“{}” becomes “{}” · {}×",
                                c.heard, c.intended, c.count
                            ));
                            if ui.small_button("Remove").clicked() {
                                remove_correction = Some(i);
                            }
                        });
                    }
                });
        }
        if !self.learning.vocabulary.is_empty() {
            let mut terms: Vec<(&String, &Term)> = self.learning.vocabulary.iter().collect();
            terms.sort_by(|a, b| {
                b.1.count
                    .cmp(&a.1.count)
                    .then(b.1.updated.cmp(&a.1.updated))
                    .then(a.0.cmp(b.0))
            });
            ui.label("Learned vocabulary (most used first)");
            egui::ScrollArea::vertical()
                .id_salt("learned_vocabulary")
                .max_height(120.0)
                .show(ui, |ui| {
                    for (key, term) in terms {
                        ui.horizontal(|ui| {
                            ui.label(format!("{} · {}×", term.term, term.count));
                            if ui.small_button("Remove").clicked() {
                                remove_term = Some(key.clone());
                            }
                        });
                    }
                });
        }
        if let Some(i) = remove_correction {
            self.learning.corrections.remove(i);
            self.save_learning();
        }
        if let Some(key) = remove_term {
            self.learning.vocabulary.remove(&key);
            self.save_learning();
        }
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut self.teach_heard)
                .on_hover_text("Misheard phrase");
            ui.label("to");
            ui.text_edit_singleline(&mut self.teach_intended)
                .on_hover_text("What you actually meant");
            if ui.button("Teach correction").clicked() {
                if self.learning.add_explicit(&self.teach_heard, &self.teach_intended) {
                    self.teach_heard.clear();
                    self.teach_intended.clear();
                    self.save_learning();
                } else {
                    self.status = "Enter a misheard phrase and what you meant.".into();
                }
            }
        });
        if ui.button("Forget all learned data").clicked() {
            self.learning.clear();
            self.save_learning();
        }
        ui.label("Portable learning JSON path");
        ui.text_edit_singleline(&mut self.learning_path);
        ui.horizontal(|ui| {
            if ui.button("Export learning").clicked() {
                self.status = match serde_json::to_vec_pretty(&self.learning)
                    .map_err(|e| e.to_string())
                    .and_then(|b| {
                        fs::write(&self.learning_path, b).map_err(|e| e.to_string())
                    }) {
                    Ok(_) => "Learning data exported".into(),
                    Err(e) => e,
                };
            }
            if ui.button("Review learning import").clicked() {
                match fs::read(&self.learning_path)
                    .map_err(|e| e.to_string())
                    .and_then(|b| {
                        serde_json::from_slice::<Learning>(&b).map_err(|e| e.to_string())
                    }) {
                    Ok(l) => self.pending = Some(Pending::ImportLearning(l)),
                    Err(e) => self.status = e,
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Play music service");
            let selected = MUSIC_SERVICES
                .iter()
                .find(|(id, _)| *id == self.settings.music_service)
                .map(|(_, name)| *name)
                .unwrap_or("YouTube (plays the top result)");
            egui::ComboBox::from_id_salt("music_service")
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    for (id, name) in MUSIC_SERVICES {
                        if ui
                            .selectable_label(self.settings.music_service == *id, *name)
                            .clicked()
                        {
                            self.settings.music_service = (*id).to_owned();
                            self.persist_settings();
                        }
                    }
                });
            ui.small("Used for “play <song or artist>”");
        });
        ui.horizontal(|ui| {
            if ui
                .checkbox(
                    &mut self.settings.sounds_enabled,
                    "Sounds for record start, completion and confirmation",
                )
                .changed()
            {
                self.persist_settings();
            }
            if ui
                .checkbox(&mut self.settings.toasts_enabled, "Tray notifications (toasts)")
                .changed()
            {
                self.persist_settings();
            }
            if ui
                .checkbox(&mut self.settings.spoken_replies, "Spoken replies (Windows voice)")
                .changed()
            {
                self.persist_settings();
            }
        });
        if ui
            .checkbox(&mut self.settings.always_on_top, "Keep main window on top")
            .changed()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                if self.settings.always_on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                },
            ));
        }
        ui.separator();
        ui.label("Floating orb & startup");
        egui::ComboBox::from_id_salt("orb_corner")
            .selected_text(format!("Orb corner: {}", self.settings.orb_corner.label()))
            .show_ui(ui, |ui| {
                for corner in OrbCorner::ALL {
                    ui.selectable_value(&mut self.settings.orb_corner, corner, corner.label());
                }
            });
        egui::ComboBox::from_id_salt("startup_mode")
            .selected_text(format!("Start in: {}", self.settings.startup_mode.label()))
            .show_ui(ui, |ui| {
                for mode in StartupMode::ALL {
                    ui.selectable_value(&mut self.settings.startup_mode, mode, mode.label());
                }
            });
        ui.small(
            "Drag the orb to snap it to the nearest screen corner. In orb and background mode, wake-word or continuous listening starts automatically when enabled. Pending confirmations always bring the full window back.",
        );
        if ui
            .checkbox(
                &mut self.settings.start_with_windows,
                "Start NeedleDive when I sign in to Windows",
            )
            .changed()
        {
            match system::set_start_with_windows(self.settings.start_with_windows) {
                Ok(()) => {
                    self.status = if self.settings.start_with_windows {
                        "NeedleDive will start with Windows".into()
                    } else {
                        "Removed NeedleDive from Windows startup".into()
                    };
                }
                Err(e) => {
                    self.settings.start_with_windows = !self.settings.start_with_windows;
                    self.status = e;
                }
            }
            self.persist_settings();
        }
        ui.small("Only one NeedleDive instance runs at a time; launching it again brings the existing window forward.");
        ui.add(egui::Slider::new(&mut self.memory.limit_mb, 10..=2048).text("Memory limit (MB)"));
        ui.separator();
        ui.label(format!(
            "Recommended model updates: {}",
            if self.updates.is_empty() {
                "none reported".into()
            } else {
                self.updates.join(", ")
            }
        ));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.model_busy, egui::Button::new("Check updates"))
                .clicked()
            {
                self.model_busy = true;
                self.check_models(false);
                self.status = "Checking models…".into();
            }
            if ui
                .add_enabled(
                    !self.model_busy && !self.updates.is_empty(),
                    egui::Button::new("Download recommended updates"),
                )
                .clicked()
            {
                self.model_busy = true;
                self.check_models(true);
                self.status = "Downloading recommended updates…".into();
            }
        });
        ui.label("Updates apply to the default model files. Custom paths remain unchanged.");
        theme::section(ui, "App updates");
        ui.small(&self.update_status);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.update_busy,
                    egui::Button::new(if self.update_busy {
                        "Checking for app updates…"
                    } else {
                        "Check for app updates"
                    }),
                )
                .clicked()
            {
                self.update_busy = true;
                self.update_status = "Checking GitHub Releases…".into();
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Event::Update(system::check_update()));
                });
            }
            if self.update_latest.is_some()
                && ui.button("Open release page").clicked()
            {
                self.status = match actions::open(std::ffi::OsStr::new(RELEASES_URL)) {
                    Ok(()) => "Opened the latest release page in your browser".into(),
                    Err(e) => e,
                };
            }
        });
        ui.separator();
        ui.label("Optional vision model (VLM)");
        egui::ComboBox::from_id_salt("vlm_preset")
            .selected_text(self.settings.vlm.preset.label())
            .show_ui(ui, |ui| {
                for preset in vlm::VlmPreset::ALL {
                    ui.selectable_value(&mut self.settings.vlm.preset, preset, preset.label());
                }
            });
        let vlm_status = vlm::inspect(&self.root, &self.settings.vlm);
        ui.small(&vlm_status.summary);
        if self.settings.vlm.preset != vlm::VlmPreset::Off {
            for (label, value) in [
                ("VLM model path (blank = auto-detect)", &mut self.settings.vlm.model_path),
                ("VLM mmproj projector path (.gguf)", &mut self.settings.vlm.mmproj_path),
                ("VLM runner path (llama-mtmd-cli.exe)", &mut self.settings.vlm.runner_path),
            ] {
                ui.label(label);
                ui.text_edit_singleline(value);
            }
            ui.small("Completely optional. Phone-side VLM usage can later be gated by subscription quotas.");
        }
        if ui.button("Open setup screen").clicked() {
            self.settings.setup_done = false;
        }
        ui.separator();
        for (label, value) in [
            ("Cactus runner", &mut self.settings.runner),
            ("Whistle model", &mut self.settings.speech),
            ("Needle model", &mut self.settings.command),
        ] {
            ui.label(label);
            ui.text_edit_singleline(value);
        }
        ui.separator();
        ui.label("Speech recognition backend");
        let is_tinyasr = self.settings.speech_backend.eq_ignore_ascii_case("tinyasr");
        let mut backend_changed = false;
        egui::ComboBox::from_id_salt("speech_backend")
            .selected_text(if is_tinyasr {
                "TinyASR (local INT4)"
            } else {
                "Cactus Whistle (recommended)"
            })
            .show_ui(ui, |ui| {
                backend_changed |= ui
                    .selectable_value(
                        &mut self.settings.speech_backend,
                        "cactus".into(),
                        "Cactus Whistle (recommended)",
                    )
                    .changed();
                backend_changed |= ui
                    .selectable_value(
                        &mut self.settings.speech_backend,
                        "tinyasr".into(),
                        "TinyASR (local INT4)",
                    )
                    .changed();
            });
        if backend_changed {
            self.persist_settings();
        }
        if is_tinyasr {
            ui.small("TinyASR uses its own INT4 .tzf model packs plus Silero VAD from Hugging Face (TelegramMessenger/TinyASR). The Cactus Whistle model above is not used while TinyASR is selected.");
            for (label, value) in [
                (
                    "TinyASR model pack (.tzf, blank = auto-detect in data/models/tinyasr)",
                    &mut self.settings.tinyasr_model,
                ),
                (
                    "TinyASR Silero VAD (.onnx, blank = auto-detect)",
                    &mut self.settings.tinyasr_vad,
                ),
            ] {
                ui.label(label);
                ui.text_edit_singleline(value);
            }
            ui.small(crate::tinyasr_local::status(
                &self.root,
                &self.settings.tinyasr_model,
                &self.settings.tinyasr_vad,
            ));
            if ui
                .add_enabled(
                    !self.model_busy,
                    egui::Button::new("Download TinyASR English model (en/es/it/pt)"),
                )
                .clicked()
            {
                self.model_busy = true;
                let root = self.root.clone();
                let tx = self.tx.clone();
                self.status = "Downloading TinyASR model pack and Silero VAD…".into();
                std::thread::spawn(move || {
                    let _ = tx.send(Event::TinyAsr(models::download_tinyasr(&root)));
                });
            }
            ui.small("Model downloads are stored locally in data/models/tinyasr and are never committed or bundled with the app.");
        }
        if ui.button("Save settings").clicked() {
            self.save_settings();
            self.save_memory();
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // Re-check after winit applied the previous frame's viewport commands.
        self.sync_tool_window();
        let fg = win::foreground_window();
        if fg != 0 && !win::is_own_window(fg) {
            self.previous_window = fg;
        }
        self.receive();
        if self.hotkey_pressed {
            self.hotkey_pressed = false;
            self.on_hotkey(ctx);
        }
        if self.startup_pending {
            self.startup_pending = false;
            self.apply_startup_compact(ctx);
        }
        if self.busy || self.apps_busy || self.model_busy || self.vlm_setup_busy || self.update_busy
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if !self.reminders.is_empty() {
            let now = Instant::now();
            let mut fired = Vec::new();
            self.reminders.retain(|r| {
                if r.due <= now {
                    fired.push(r.text.clone());
                    false
                } else {
                    true
                }
            });
            for text in fired {
                self.status = format!("Reminder: {text}");
                if self.settings.sounds_enabled {
                    system::beep(system::Beep::Confirm);
                }
                if self.settings.toasts_enabled {
                    system::toast("NeedleDive reminder", &text);
                }
            }
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if self.test_capture.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
            let ended = self
                .test_capture
                .as_mut()
                .is_some_and(|c| c.speech_finished() || c.seconds() >= 8.0);
            if ended {
                if self.test_capture.as_ref().is_some_and(|c| !c.heard_speech()) {
                    self.test_capture = None;
                    self.test_result =
                        "No speech detected — check the microphone and level meter.".into();
                } else if let Some(capture) = self.test_capture.take() {
                    match capture.finish() {
                        Ok(wav) => {
                            let tx = self.tx.clone();
                            let cactus = self.cactus();
                            let keywords = self.learn_keywords();
                            let language = self.settings.speech_language.clone();
                            self.test_result = "Transcribing…".into();
                            std::thread::spawn(move || {
                                let res = cactus.transcribe(wav.path(), &keywords, &language);
                                drop(wav);
                                let _ = tx.send(Event::MicTest(res));
                            });
                        }
                        Err(e) => self.test_result = format!("Microphone test failed: {e}"),
                    }
                }
            }
        }
        let tray_events: Vec<_> = self
            .tray
            .as_ref()
            .map(|t| t.events.try_iter().collect())
            .unwrap_or_default();
        for event in tray_events {
            match event {
                tray::Command::Show => self.show_full(ctx),
                tray::Command::Compact => self.set_compact(ctx, true),
                tray::Command::Background => self.enter_background(ctx),
                tray::Command::Quit => self.request_quit(ctx),
            }
        }
        if self.compact && self.pending.is_some() {
            self.show_full(ctx);
        }
        if self.quit_pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        if self.focus_frames > 0 && !self.compact {
            self.focus_frames -= 1;
            if let Some(hwnd) = win::app_window() {
                win::bring_to_front(hwnd);
            }
            ctx.request_repaint();
        }
        if self
            .quit_pending
            .is_some_and(|t| t.elapsed() > Duration::from_millis(1500))
        {
            std::process::exit(0);
        }
        let ended =
            self.settings.auto_stop && self.capture.as_mut().is_some_and(|c| c.speech_finished());
        if self.capture.is_some() {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        if ended && self.capture.as_ref().is_some_and(|c| !c.heard_speech()) {
            self.capture = None;
            self.dictating = false;
            if !self.continuous_active {
                self.status = "No speech detected · try again".into();
            }
        } else if ended || self.capture.as_ref().is_some_and(|c| c.seconds() >= 30.0) {
            self.listen();
        }
        if self.continuous_active
            && !self.wake_active
            && !self.busy
            && !self.wake_busy
            && self.capture.is_none()
            && self.pending.is_none()
        {
            ctx.request_repaint_after(Duration::from_millis(50));
            self.wake_capture = None;
            self.listen();
        } else if self.wake_active
            && !self.busy
            && self.capture.is_none()
            && self.pending.is_none()
        {
            ctx.request_repaint_after(Duration::from_millis(50));
            if self.wake_capture.is_none() {
                let wake_cfg = audio::EndpointConfig {
                    threshold: self.settings.endpoint_threshold.clamp(0.002, 0.1),
                    silence_ms: self.settings.endpoint_silence_ms.clamp(500, 1100),
                };
                match self.open_mic(wake_cfg) {
                    Ok((c, _)) => self.wake_capture = Some(c),
                    Err(e) => {
                        self.wake_active = false;
                        self.status = format!("Wake microphone: {e}");
                    }
                }
            }
            let wake_ended = self
                .wake_capture
                .as_mut()
                .is_some_and(|c| c.speech_finished());
            let wake_limit = if self.awaiting_command || self.continuous_active {
                30.0
            } else {
                10.0
            };
            let wake_too_long = self
                .wake_capture
                .as_ref()
                .is_some_and(|c| c.seconds() >= wake_limit);
            if wake_ended || wake_too_long {
                let clipped = if let Some(capture) = self.wake_capture.as_mut() {
                    if !capture.heard_speech() {
                        // Quiet stretch: keep the stream running and reset the clip.
                        let _ = capture.take_clip();
                        None
                    } else {
                        Some(capture.take_clip())
                    }
                } else {
                    None
                };
                if let Some(result) = clipped {
                    match result {
                        Ok(wav) => {
                            if self.wake_queue.len() >= 4 {
                                self.wake_queue.pop_front();
                            }
                            self.wake_queue.push_back(wav);
                            self.dispatch_wake_queue();
                        }
                        Err(e) => {
                            self.wake_active = false;
                            self.wake_capture = None;
                            self.status = format!("Wake listening stopped: {e}");
                        }
                    }
                }
            }
        } else if self.wake_capture.is_some() {
            self.wake_capture = None;
        }
        if self.wake_active {
            self.dispatch_wake_queue();
        }
        if self.wake_busy {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if self.compact {
            if !self.hidden {
                self.orb_ui(ctx);
            }
            return;
        }
        theme::world(ctx);
        if !self.settings.setup_done {
            egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
                theme::glass_bar(ui);
                ui.label(&self.status);
            });
            egui::CentralPanel::default().show(ctx, |ui| {
                self.setup_ui(ui);
            });
            return;
        }
        egui::TopBottomPanel::top("header")
            .exact_height(58.0)
            .show(ctx, |ui| {
                theme::glass_bar(ui);
                ui.horizontal_centered(|ui| {
                    ui.add_space(4.0);
                    theme::brand(ui);
                    ui.add_space(22.0);
                    for (i, name) in ["Voice", "Workspace", "Memory", "Settings"]
                        .iter()
                        .enumerate()
                    {
                        if theme::tab(ui, name, self.tab == i).clicked() {
                            self.tab = i;
                        }
                    }
                });
                theme::header_seam(ui);
            });
        egui::TopBottomPanel::bottom("status")
            .show(ctx, |ui| {
                theme::glass_bar(ui);
                ui.horizontal_centered(|ui| {
                    let busy = self.busy || self.wake_busy || self.capture.is_some();
                    theme::status_light(ui, self.orb_state_color(), busy);
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.status).color(theme::STEEL_TEXT),
                        )
                        .truncate(),
                    );
                    // Right-to-left: the first widget added sits furthest right.
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("AUTONOMY · {}", self.autonomy_label()))
                                .small()
                                .color(theme::STEEL_DIM),
                        );
                        ui.add_space(6.0);
                        if self.tray.is_some() && ui.small_button("Hide to background").clicked() {
                            self.enter_background(ctx);
                        }
                        if ui.small_button("Floating orb").clicked() {
                            self.set_compact(ctx, true);
                        }
                    });
                });
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            theme::hud_corners(ui);
            egui::ScrollArea::vertical().show(ui, |ui| {
                let full = ui.max_rect();
                let width = full.width().min(TAB_COLUMN);
                let left = full.center().x - width * 0.5;
                let column = egui::Rect::from_min_size(
                    egui::pos2(left, full.top()),
                    egui::vec2(width, full.height()),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
                    theme::plate(ui, |ui| match self.tab {
                        0 => self.voice_ui(ui, ctx),
                        1 => self.workspace_ui(ui),
                        2 => self.memory_ui(ui),
                        _ => self.settings_ui(ui, ctx),
                    });
                });
            });
        });
        if self.pending.is_some() {
            let title = match self.pending.as_ref().unwrap() {
                Pending::Action(p) => p.label(),
                Pending::SaveFile(path, _) => format!("Replace contents of {}?", path.display()),
                Pending::ImportMemory(m) => format!("Merge {} facts into memory?", m.facts.len()),
                Pending::ImportLearning(l) => format!(
                    "Merge {} learned corrections and vocabulary into learning data?",
                    l.corrections.len()
                ),
            };
            let mut accept = false;
            let mut cancel = false;
            egui::Window::new("Review action")
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(title);
                    ui.horizontal(|ui| {
                        accept = ui.button("Confirm").clicked();
                        cancel = ui.button("Cancel").clicked();
                    });
                });
            if accept {
                if let Some(p) = self.pending.take() {
                    self.confirm(p);
                }
            } else if cancel {
                self.pending = None;
                self.stop_routine("canceled");
                self.status = "Canceled".into();
            }
        }
    }
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Only the compact orb uses per-pixel transparency; the full window is opaque gunmetal.
        if self.compact {
            [0.0; 4]
        } else {
            theme::GUNMETAL.to_normalized_gamma_f32()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Area = Area {
        x: 0.0,
        y: 0.0,
        w: 1920.0,
        h: 1040.0,
    };

    #[test]
    fn orb_corners_sit_inside_the_work_area() {
        for corner in OrbCorner::ALL {
            let pos = WORK.corner_pos(corner, ORB_WINDOW, ORB_MARGIN);
            assert!(pos.x >= ORB_MARGIN && pos.x + ORB_WINDOW <= WORK.w - ORB_MARGIN + 0.01);
            assert!(pos.y >= ORB_MARGIN && pos.y + ORB_WINDOW <= WORK.h - ORB_MARGIN + 0.01);
        }
        assert_eq!(
            WORK.corner_pos(OrbCorner::TopRight, ORB_WINDOW, ORB_MARGIN),
            egui::pos2(1920.0 - ORB_WINDOW - ORB_MARGIN, ORB_MARGIN)
        );
        assert_eq!(
            WORK.corner_pos(OrbCorner::BottomLeft, ORB_WINDOW, ORB_MARGIN),
            egui::pos2(ORB_MARGIN, 1040.0 - ORB_WINDOW - ORB_MARGIN)
        );
    }

    #[test]
    fn orb_snaps_to_the_nearest_corner_of_a_secondary_monitor() {
        // A monitor to the left of the primary one, with a taskbar at the bottom.
        let area = Area {
            x: -1600.0,
            y: -200.0,
            w: 1600.0,
            h: 860.0,
        };
        assert_eq!(area.nearest_corner(egui::pos2(-1500.0, -100.0)), OrbCorner::TopLeft);
        assert_eq!(area.nearest_corner(egui::pos2(-100.0, -100.0)), OrbCorner::TopRight);
        assert_eq!(area.nearest_corner(egui::pos2(-1500.0, 600.0)), OrbCorner::BottomLeft);
        assert_eq!(area.nearest_corner(egui::pos2(-100.0, 600.0)), OrbCorner::BottomRight);
        let pos = area.corner_pos(OrbCorner::BottomRight, ORB_WINDOW, ORB_MARGIN);
        assert_eq!(
            pos,
            egui::pos2(
                area.x + area.w - ORB_WINDOW - ORB_MARGIN,
                area.y + area.h - ORB_WINDOW - ORB_MARGIN
            )
        );
    }

    #[test]
    fn older_settings_files_get_default_orb_and_startup_preferences() {
        let legacy = r#"{"autonomy":1,"project":"Old","setup_done":true}"#;
        let settings: Settings = serde_json::from_str(legacy).unwrap();
        assert_eq!(settings.orb_corner, OrbCorner::TopRight);
        assert_eq!(settings.startup_mode, StartupMode::Full);
        assert!(settings.setup_done);
    }

    #[test]
    fn orb_preferences_round_trip_as_snake_case() {
        let mut settings = Settings::default();
        settings.orb_corner = OrbCorner::BottomLeft;
        settings.startup_mode = StartupMode::Background;
        let json = serde_json::to_string(&settings).unwrap();
        assert!(json.contains(r#""orb_corner":"bottom_left""#));
        assert!(json.contains(r#""startup_mode":"background""#));
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.orb_corner, OrbCorner::BottomLeft);
        assert_eq!(back.startup_mode, StartupMode::Background);
    }
}
