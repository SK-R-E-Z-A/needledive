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

Windows is the primary Rust/egui prototype in `windows/rust-app/`. It includes voice capture with tunable pause detection, high-pass/loudness preprocessing and a configurable speech language (default `en`), opt-in fuzzy wake-word and continuous listening, Cactus CLI integration, filler stripping, environment-aware voice corrections, learning from daily usage (`learning.rs` / `data/learning.json`: learned heard→intended corrections, ranked vocabulary fed into Whistle keyword hints and Needle context, editable transcript + **Re-interpret corrected text**, Settings learning controls), an expanded action catalog (open/close/resize apps, scroll, UI Automation click/type, project search), screen OCR, an optional VLM adapter with a first-run setup screen, categorized project memory with subsumption compaction, generalized routine learning, a single corner orb with tray-only background mode (corner snap, native right-click menu, start-in Full/Orb/Background settings), and a text editor. The Python/Tk version remains a reference. The other versions have native UI, recording and model-selection code plus adapters that require the matching Cactus SDK. Rust builds clean with 33/33 unit tests, the combined 87-case command evaluation passes (100%), and `--self-test` passes against the real downloaded Cactus models. Scripted window checks and a seeded UI smoke confirm orb/background startup geometry, tool-window taskbar style, the orb's native Open menu, tray restore/quit, and the Voice/Settings learning UI. The user confirmed spoken Calculator and `"Hey Needledive"` wake-word requests work (before the latest speech-tuning changes). Orb transparency/drag-snap/hover, background listening and confirmation pop-back, live microphone behavior of the new speech tuning and daily-usage learning, close/resize, UI Automation, continuous listening, and Qwen2.5-VL inference still need device testing. Other platform builds remain unverified. See the target's local guide for setup and limitations.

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
