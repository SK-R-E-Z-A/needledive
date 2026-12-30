# Windows Rust prototype

This is the primary Windows implementation. The Python prototype in `../needledive/` remains available for reference.

## Run

From this directory, with Rust and the Windows MSVC build tools installed:

    $env:CARGO_HOME = Join-Path (Get-Location).Path '.cargo-home'
    cargo run --locked

The app defaults to `data/` beside Cargo.toml. Set `NEEDLEDIVE_HOME` to use another data folder. This machine already has the Cactus runner and recommended weights in `data/`. For a fresh checkout, run `./bootstrap.ps1` to download the Cactus 4.0.0 Windows x64 runner and current recommended weights. Downloads are separate from source control.

## Verify

    cargo test --locked
    cargo run --locked -- --self-test
    cargo run --locked -- --evaluate

The self-test checks the command pipeline and invokes Whistle with a silent WAV. It does not use the microphone. The evaluation runs 87 scripted requests through the combined router, Needle and literal fallback. It never executes actions. Edit `assets/command-eval.json` to add cases.

## Use

- **Setup screen** — on first launch (or via Settings → Open setup screen), download or skip the optional default **Qwen2.5-VL-3B-Instruct Q4_K_M** vision model bundle (`mmproj` projector + `llama-mtmd-cli.exe`). Core speech, commands, UI Automation, and OCR work without it.
- **Voice** — click the orb to start. By default recording ends after about 1.1 seconds of silence following speech (tunable in Settings). Recordings are high-pass filtered (~80 Hz) and loudness-normalized, and sent at the device's native sample rate; the speech model language is set to `en` by default (editable in Settings; leave blank to auto-detect). Opt into **wake-word listening** (`"Hey Needledive"` or `"Hey Needle"`) and **continuous listening** (keeps listening after each command; say `"stop listening"` or `"go to sleep"` to pause). Wake-word matching tolerates small mishearings such as `"Hay NeedleDive"`, `"need to dive"` or `"needle live"`, while still rejecting extra trailing letters. Typed commands also work. If words were misheard, edit the transcript and click **Re-interpret corrected text**; NeedleDive learns the correction.
- **Learning from daily usage** — on by default. Successful commands add their meaningful words (plus matched app names and short arguments) to the speech hints so Whistle recognizes them more reliably; the top learned vocabulary is also shown to Needle for spelling. Whenever the transcript differs from what the microphone heard, the heard → intended change is saved as a correction and applied to future transcripts before routing. Learning state lives in `data/learning.json`; Settings lets you toggle learning, review or remove learned corrections/vocabulary, teach a correction manually, or forget all learned data.
- **Corner orb** — select **Floating orb** in the top bar (or start in orb mode). The small transparent orb shows its state (idle, listening, working, continuous, wake word) and its status text on hover. Click it to talk, drag it to move it so it snaps to the nearest corner of the current monitor (the corner is remembered in `settings.json`, primary monitor first), and right-click it for a native menu: **Open NeedleDive**, **Hide to background**, a contextual **Cancel recording** / **Stop listening** / **Start wake-word listening**, and **Quit NeedleDive**. A dark circular badge is painted behind the orb so it remains a clear round button even if window transparency is unavailable.
- **Background mode** — **Hide to background** (in the orb menu, top bar, or tray) leaves only the tray icon and removes the window from the taskbar and Alt+Tab. Wake-word or continuous listening starts automatically when enabled and keeps running. Pending confirmations pop the full window back. The tray icon opens the full window on left-click; right-click offers **Show full window**, **Show floating orb**, **Hide to background**, and **Quit NeedleDive**. Returning to the full window brings it to the foreground, and **Quit NeedleDive** closes the native window directly so it works from the orb and background modes.
- **Startup & orb settings** — Settings → **Floating orb & startup** remembers the orb corner and lets you start in **Full window**, **Floating orb**, or **Background (tray only)** mode, plus **Keep main window on top**.
- **Workspace** — select a project name and folder, read its architecture documents, request a primary-screen OCR capture, **Inspect active window UI** via Windows UI Automation, or run **Describe screen (VLM)** when an optional VLM is enabled. The text editor opens an explicitly entered file path and asks before saving.
- **Memory** — review, add (with category), filter, remove, and compact facts (canonical dedup + conservative whole-phrase subsumption). Export or import portable JSON. Default budget is 200 MB.
- **Settings** — select Manual, Auto or Full; tune pause threshold/duration and the speech language; toggle wake-word, continuous listening, and routine learning; manage learning from daily usage (learned words and corrections); choose orb corner, startup mode (full, orb, or background) and always-on-top; configure optional VLM preset/paths; and check or download recommended Cactus model updates.
- **Commands** — open/close/resize apps (`maximize`, `minimize`, `restore`, `WIDTHxHEIGHT`), open the project, folders, files, websites, or Windows Settings, search project files, scroll up/down, click named UI elements, type into named input boxes, read screen OCR, or remember a fact.

## Current limits

Manual confirms every proposal. Auto runs routine opens, searches, screen reads and scrolls directly while confirming closes, resizes, clicks, typing and memory facts. Full runs all supported proposals directly. Editor saves and memory imports always retain their separate review.

Conversational filler words (`um`, `uh`, leading `"Well,"`, `"Okay,"`, etc.) are stripped before routing. Speech hints include learned vocabulary first, then installed apps, then currently open window titles/processes (capped at 256 entries), and voice correction handles close spellings (including `"breath"` → Brave and misheard `"close"` verbs/substrings against uniquely matching open windows). Ambiguous matches are left unchanged. Learned corrections are applied word-by-word (longest phrase first) before the built-in voice correction; case-only or function-word changes are ignored, and the vocabulary/correction lists are capped at 800 terms / 400 pairs.

Speech recognition is tuned for English voice commands: Whistle is called with `--audio-language en` unless the Settings language field is cleared, and captures are cleaned with a one-pole ~80 Hz high-pass filter plus RMS normalization (capped gain and peak limiting, silence left untouched). WAV files keep the capture device's native sample rate because Cactus accepts any PCM rate, avoiding a lossy linear resample to 16 kHz. Fuzzy wake-word matching compares consecutive word groupings against the configured wake phrase by edit distance (`"needledive"` accepts up to two edits across multiple words, one edit for a single shortened word such as `"needlediv"`, and exact-only matching for short wake words like `"calc"`), and checks every word boundary so a bad leading token such as `"Hay"` does not hide the wake word. There is no recorded-audio word-error-rate regression set yet; the 87-case evaluation remains text-only.

Screen understanding prefers Windows UI Automation (no model), falls back to primary-display OCR, and optionally uses a user-configured local VLM (Qwen2.5-VL CPU inference via `llama-mtmd-cli.exe` can take several seconds per capture). Semantic/LLM memory consolidation and live phone-to-PC communication remain future milestones. Diff review, test-runner, error-summary and AI code-editing features are intentionally not planned.

Background mode requires the tray icon to be available; if it is not, startup opens the full window instead. The orb and background window stay out of the taskbar and Alt+Tab via the Win32 tool-window style; the corner orb, hover state, native menu and background listening still need visual verification on the user's device.

## Layout

- `src/app.rs` — UI, setup screen, wake/continuous loops, workflow and confirmation
- `src/audio.rs` — microphone capture, configurable endpointing, high-pass/loudness preprocessing, and temporary WAV conversion
- `src/cactus.rs` — filler stripping, wake-word matching, routing, literal fallbacks, generalized routines, and Cactus runner
- `src/actions.rs` — Windows action execution, installed app & running window lookup, speech keyword hints, and UIA wrappers
- `src/uia.ps1` — Windows UI Automation inspect/click/type script
- `src/vlm.rs` — optional VLM preset/discovery, bundle downloader, and `describe_screen()` adapter
- `src/tray.rs` — tray icon and menu
- `src/win.rs` — Win32 helpers: work-area and window rectangles, native popup menu, off-screen parking, tool-window taskbar style
- `src/eval.rs`, `assets/command-eval.json` — 87-case non-executing command evaluation
- `assets/tools.json` — tool descriptions
- `src/screen.rs` and `src/screen.ps1` — user-initiated OCR
- `src/memory.rs` — categorized compact facts, subsumption compaction, and routine matching
- `src/learning.rs` — daily-usage learning: learned corrections, vocabulary, and keyword hints
- `src/models.rs` and `src/models.ps1` — recommended model checks and downloads

The runner and model files are kept in `data/`, which is ignored by Git. The Cargo cache and build output are local and ignored as well.
