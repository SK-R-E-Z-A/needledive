# Windows interface

The Windows Rust prototype (`../rust-app/`) implements the desktop window, orb interaction, transcript, confirmation dialogs, inline results and settings, adapting the visual direction in [Design.md](../../Design.md) to keyboard and mouse.

## Implemented desktop behavior

- **Corner orb** — ~100 logical px transparent, borderless, always-on-top window with a state ring/sphere color (idle, listening, working, continuous, wake word), a caption and a hover status pill. A dark circular badge behind the orb is the fallback when transparency is unavailable.
- **Pointer controls** — left-click talks, drag moves the orb and snaps it to the nearest corner of the current monitor's work area (persisted as `orb_corner`, primary monitor first), right-click opens a native Win32 popup menu (Open NeedleDive, Hide to background, contextual recording/listening controls, Quit).
- **Background mode** — tray-only mode parks the window as a 1×1 off-screen surface so listening timers keep running, hides it from the taskbar and Alt+Tab via `WS_EX_TOOLWINDOW`, auto-starts wake-word or continuous listening when enabled, and pops the full window back for pending confirmations.
- **Settings** — start in Full window, Floating orb or Background; choose the orb corner; keep the main window on top; tune pause detection, wake word, continuous listening, routine learning, VLM and model updates.

## Future work

Verify the orb/background visuals, transparency fallback, drag/snap on multi-monitor and mixed-DPI setups, menu actions and background listening on the device, then document accessibility and remaining desktop decisions here. Keep other platforms' implementation details in their own folders.
