# macOS

This folder owns the independent macOS version of NeedleDive. Keep all macOS-specific implementation plans and future files here.

## Areas

- [audio](audio/README.md) — microphone capture and interruptions.
- [cactus](cactus/README.md) — Whistle and Needle integration planning.
- [actions](actions/README.md) — approved native tasks and outcomes.
- [permissions](permissions/README.md) — platform permission experience.
- [ui](ui/README.md) — desktop interface and interaction states.

Use [shared references](../shared/README.md) for neutral task meanings. Do not depend on another platform version's implementation. Verify macOS requirements independently before implementation.

## Implementation status

The initial SwiftUI interface is in Sources/NeedleDiveMac. The Swift package is a desktop UI foundation. Audio, models and actions remain pending.
