# NeedleDive agent guide

Read this first, then [current handoff](docs/PROJECT-STATUS.md). Open only the platform guide and source files relevant to your task.

## Project in one minute

NeedleDive is a voice assistant with four independent implementations. The intended flow is microphone → Cactus Whistle transcription → Cactus Needle proposal → user confirmation when needed → native action → visible result. Whistle and Needle are the recommended models. Users may choose compatible local alternatives. Models are downloaded separately from the app.

## Where to work

| Target | Entry point | Local guide |
| --- | --- | --- |
| Windows | `windows/rust-app/src/main.rs` | [Windows](windows/AGENTS.md) |
| macOS | `macos/Sources/NeedleDiveMac/NeedleDiveApp.swift` | [macOS](macos/AGENTS.md) |
| Android | `android/app/src/main/java/com/needledive/android/MainActivity.kt` | [Android](android/AGENTS.md) |
| iPhone | `ios/NeedleDive/NeedleDiveApp.swift` | [iPhone](ios/AGENTS.md) |

Keep platform code, assets, preferences and integrations inside its own directory. Do not import another platform's implementation. `shared/` contains reference documentation only. `docs/` holds design decisions and planning.

## Current state

Windows is the primary Rust/egui prototype in `windows/rust-app/`. It includes voice capture with tunable pause detection, high-pass/loudness preprocessing and a configurable speech language (default `en`), opt-in fuzzy wake-word and continuous listening (the wake-word microphone stream stays live while transcribing so the command after the wake phrase is not dropped), Cactus CLI integration, filler stripping, broader natural command phrasing with a full-catalog Needle fallback for unscripted requests, environment-aware voice corrections, learning from daily usage (`learning.rs` / `data/learning.json`: learned heard→intended corrections, ranked vocabulary fed into Whistle keyword hints and Needle context, editable transcript + **Re-interpret corrected text**, fuzzy recovery of misheard command verbs and app/window names such as "oppen notion" → Open Notion, word-level learning of misheard verbs and app names, majority-vote resolution when similar requests are misheard repeatedly, Settings learning controls), an expanded action catalog (open/close/resize apps, scroll, UI Automation click/type with screen-OCR/visible-label and solid-color button click fallback, option clicks like "click on C" vs key presses like "click C", key presses and modifier combinations like "click enter"/"click A"/"press ctrl shift plus t", chained commands joined by "and"/"then"/"and then" such as "type C and click enter", project search), screen OCR, an optional VLM adapter with a first-run setup screen, categorized project memory with subsumption compaction, generalized routine learning, a fully transparent red-vapor/power-arc orb with a gunmetal-and-brushed-steel Ultron-inspired theme (`theme.rs`) and a tray-only background mode (corner snap, native right-click menu, start-in Full/Orb/Background settings), a text editor, a global push-to-talk hotkey with dictation-into-focused-app, mic picker with live level meter and test phrase, start with Windows + single instance, window focus/snap/monitor moves, undo/reopen, volume/media/lock, clipboard copy/paste, reminders with toasts/sounds, named multi-step routines, command history with Re-run, learning JSON export/import, speech-language presets, a GitHub Releases app-update check, music requests ("play <song/artist>" opens the chosen service in the default browser, YouTube resolves the top result; "play the first video"/"top result" clicks the first video on the page already open instead of searching), a local personal profile (`profile.rs` / `data/profile.json`, never sent to models or learned vocabulary) with voice updates ("remember my email is …", "forget my email") and form filling ("fill the form", optional overwrite), and typing into the focused box ("type <text>", returning to the last external window first). The UI is English-only (no UI localization yet). The Python/Tk version remains a reference. The other versions have native UI, recording and model-selection code plus adapters that require the matching Cactus SDK. Rust builds clean with 57/57 unit tests, the combined 178-case command evaluation passes (100%), and `--self-test` passes against the real downloaded Cactus models. Scripted window checks and a seeded UI smoke confirm orb/background startup geometry, tool-window taskbar style, the orb's native Open menu, tray restore/quit, and the Voice/Settings learning UI. The user confirmed spoken Calculator and `"Hey Needledive"` wake-word requests work (before the latest speech-tuning changes). Orb transparency/drag-snap/hover, background listening and confirmation pop-back, live microphone behavior of the new speech tuning and daily-usage learning, close/resize, UI Automation, continuous listening, and Qwen2.5-VL inference still need device testing, as do the new desktop features (hotkey registration, dictation typing into other apps, giving focus, snapping/monitor moves, volume/media keys, lock, clipboard copy/paste, reminder toasts, routine execution, single-instance bring-to-front, start with Windows, app update check). The newest batch also still needs device testing: browser opening for each music service/fallback, real form filling on web and Win32/WPF fields, typing into a focused external app and returning to the previous window, and a visual pass over the new profile editor, music dropdown and Fill the form button. The key/click batch still needs device testing for key presses/combos in a real external app ("click enter" after typing YouTube, Ctrl+Shift+T), UIA/OCR/color clicking of visible buttons ("click on the red button", "click the YouTube Brazilian button"), chained commands like "type C and click enter", scrolling the previous external window with the orb open, and clicking a visible quiz option with "click on C"; its parser/splitter unit tests, live screen-scan script smoke and a PowerShell parse check of `uia.ps1` pass. The wake/understanding batch still needs device testing for capturing the command after the wake word without dropping audio and for the new spoken phrasings and full-catalog fallback; its 57 unit tests and 178 eval cases pass. The first-video click needs device testing against a real YouTube page in the foreground browser. The voice self-correction batch still needs device testing on a live microphone for fuzzy verb/app recovery ("oppen notion" → Open Notion), word-level learned verb/app fixes, and repeated-attempt majority voting; its unit tests pass (57/57). Other platform builds remain unverified. See the target's local guide for setup and limitations.

## Working conventions

- Preserve the proposal → review when required → execution boundary.
- Keep model selection independent for speech and commands. Do not bundle model weights.
- Keep platform-specific changes local. Update neutral docs only when behavior changes across versions.
- Prefer the smallest relevant verification. Report what ran and what remains untested.
- Do not commit downloaded models, SDK binaries or local build output.

## Quick verification

From `windows/rust-app/`, run `cargo test --locked` with `CARGO_HOME` set to `.cargo-home`, or use the commands in its README. `cargo run --locked -- --self-test` exercises the local models. Native builds require the corresponding platform toolchain and SDK.

## Read on demand

- [Architecture](docs/ARCHITECTURE.md) and [tool design](docs/TOOL-DESIGN.md) for flow changes.
- [Model lifecycle](docs/MODEL-LIFECYCLE.md) for intended model behavior.
- [Design](Design.md) for visual decisions.
- [Roadmap](ROADMAP.md) and [decisions](docs/DECISIONS.md) for open planning questions.
