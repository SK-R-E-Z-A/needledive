# Windows

This folder owns the independent Windows version of NeedleDive. Keep all Windows-specific implementation plans and future files here.

## Areas

- [audio](audio/README.md) — microphone capture and interruptions.
- [cactus](cactus/README.md) — Whistle and Needle integration planning.
- [actions](actions/README.md) — approved native tasks and outcomes.
- [permissions](permissions/README.md) — platform permission experience.
- [ui](ui/README.md) — desktop interface and interaction states.

Use [shared references](../shared/README.md) for neutral task meanings. Do not depend on another platform version's implementation. Verify Windows requirements independently before implementation.

## Implementation status

The primary Windows implementation is the Rust/egui prototype in [rust-app/](rust-app/README.md). It includes the single corner orb (transparent, borderless, drag-to-snap corners, native right-click menu) and a tray-only background mode with start-in Full / Orb / Background settings. See the Rust README for run, test and verification commands, and [PROJECT-STATUS.md](../docs/PROJECT-STATUS.md) for current verification and remaining device checks.

See [GETTING-STARTED.md](GETTING-STARTED.md) for the earlier Python/Tk prototype, model setup and test instructions.
