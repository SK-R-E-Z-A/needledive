# Windows guide

The primary implementation is [rust-app/](rust-app/README.md). The Python/Tk prototype under `needledive/` remains a reference.

- Entry — `rust-app/src/main.rs`; UI, setup screen, corner orb, background mode, wake/continuous loops, and workflow — `rust-app/src/app.rs`.
- Capture (endpointing, high-pass/loudness preprocessing, native-rate WAV) — `audio.rs`; Cactus runner, filler stripping, fuzzy wake-word matching, routing, routines, speech language/keyword args — `cactus.rs`; screen OCR — `screen.rs` and `screen.ps1`.
- Windows actions, open-window matching, and UI Automation — `actions.rs` and `uia.ps1`; optional VLM adapter — `vlm.rs`.
- Categorized project facts, compaction, and routine matching — `memory.rs`; daily-usage learning (`learning.json` corrections, vocabulary, keyword hints) — `learning.rs`; model updates — `models.rs` and `models.ps1`.
- Tray icon and menu — `tray.rs`; Win32 orb/background helpers (work area, popup menu, off-screen parking, tool-window style) — `win.rs`.

Use [the Rust README](rust-app/README.md) for setup, tests and current limits. The local self-test invokes the real downloaded models. The crate has 33 unit tests; the corner orb/background mode passes scripted window checks, and the Voice/Settings learning UI passes a seeded smoke check (see [the project handoff](../docs/PROJECT-STATUS.md)). The orb's visuals, drag/snap, menu actions and background listening still need user device testing, as do live microphone behavior of the speech tuning and daily-usage learning, and new Windows actions.

The old [Python guide](GETTING-STARTED.md) covers the reference prototype and its offline tests. Keep Windows changes here.


For current user feedback, known limitations and the next suggested milestones, see [the project handoff](../docs/PROJECT-STATUS.md). The Rust catalog supports opening/closing/resizing apps, scrolling, UI Automation clicking and typing, project folders, files, websites, settings, project search, screen OCR, and optional VLM screen description. See `rust-app/src/eval.rs` for the non-executing 87-case command evaluation.
