# iPhone

This folder owns the independent iPhone version of NeedleDive. Keep all iPhone-specific implementation plans and future files here.

## Areas

- [audio](audio/README.md) — microphone capture and interruptions.
- [cactus](cactus/README.md) — Whistle and Needle integration planning.
- [actions](actions/README.md) — approved native tasks and outcomes.
- [permissions](permissions/README.md) — platform permission experience.
- [ui](ui/README.md) — mobile interface and interaction states.

Use [shared references](../shared/README.md) for neutral task meanings. Do not depend on another platform version's implementation. Verify iPhone requirements independently before implementation.


## Isolation

This version owns its platform-specific plans and future implementation. Do not import or depend on Windows, macOS or the other mobile version. Use shared documentation only for neutral reference contracts.

## Implementation status

The initial SwiftUI interface is in NeedleDive/NeedleDiveApp.swift. An Xcode application target, audio, models and actions remain pending.
