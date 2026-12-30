# Decisions

## Current direction

- Maintain four separate versions for Windows, macOS, Android and iPhone.
- Keep each platform's implementation and platform-specific documentation in its own top-level folder.
- Use shared documentation for neutral contracts and design references.
- Recommend Cactus Whistle for speech-to-text and Cactus Needle for command interpretation by default.
- Let users choose compatible alternative models independently for each role.
- Plan for models to be downloaded separately from the app package.
- Plan to check for model updates at startup. Confirm download sources and the automatic download policy before implementation.
- Require confirmation when the task policy calls for it.
- Implementation has started independently for each platform. Windows has the first Python flow, and the other versions have UI foundations.

## Open decisions

The initial tool catalog, confirmation categories, model distribution sources, automatic download preferences, model compatibility requirements, transcript retention, remaining desktop interaction details and platform capability differences remain open.

## Windows desktop interaction (2026-12-30)

The Windows Rust app uses a single transparent, borderless, always-on-top corner orb (~100 logical px) instead of a full-size main window as its primary surface. Click talks, drag snaps to the nearest corner of the current monitor's work area (`orb_corner` persisted in `settings.json`), right-click opens a native Win32 menu, and a dark circular badge behind the orb is the solid fallback if transparency is unavailable. A tray-only background mode (start-in Full / Floating orb / Background) keeps the window out of the taskbar and Alt+Tab via `WS_EX_TOOLWINDOW`, parks it off-screen at 1×1 while visible so eframe keeps ticking, auto-starts wake-word or continuous listening when enabled, and restores the full window for pending confirmations. Background mode requires the tray icon. Platforms remain independent.

## Recording decisions

Record the date, context, decision, affected platforms and consequences for each future decision.


## Brand identity

Use the supplied red angular paper-plane artwork on a near-black background as the NeedleDive logo. Retain the wireframe orb for voice interaction. Platform-specific icon exports and permanent artwork storage remain open.
