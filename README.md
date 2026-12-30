# NeedleDive

Workspace for four independent voice assistant versions: Windows, macOS, Android and iPhone. Each version is intended to use Cactus Whistle for speech-to-text and Cactus Needle for command interpretation, with approved actions performed by its own native platform APIs. Integration availability remains to be verified per platform.

## Project areas

| Version | Documentation |
| --- | --- |
| Windows | [windows/](windows/README.md) |
| macOS | [macos/](macos/README.md) |
| Android | [android/](android/README.md) |
| iPhone | [ios/](ios/README.md) |

- [shared/](shared/README.md) contains optional platform-neutral design references and contracts.
- [docs/](docs/ARCHITECTURE.md) contains project-wide planning and decisions.
- [ROADMAP.md](ROADMAP.md) tracks each version separately.
- [Design.md](Design.md) records the visual direction and platform design scope.

## Separation

Each platform folder owns its audio, Cactus integration, actions, permissions and UI. Keep platform-specific files within the corresponding folder. No version should import or depend on another version's implementation. Shared documentation may describe common behavior without requiring a shared runtime.

## Intended flow

Microphone → Whistle speech-to-text → Needle command interpretation → proposed action → confirmation when needed → native action on the current platform → result shown to the user.

## Status

Windows now has a primary [Rust prototype](windows/rust-app/README.md) with local voice inference, opt-in wake-word and continuous listening, a single corner orb with corner snapping, native right-click menu and tray-only background mode (`settings.json` start-in modes: full window, floating orb, background), open/close/resize window control, Windows UI Automation (click/type/inspect), OCR, an optional VLM adapter (`Qwen2.5-VL-3B-Instruct` / `SmolVLM-2.2B`) with a first-run setup screen, categorized compact memory with compaction, and a text editor. The earlier Python prototype remains available. macOS, Android and iPhone have separate recording, model-selection and conditional Cactus adapters. Native SDK linking and device validation remain pending. See [Windows getting started](windows/GETTING-STARTED.md).

## Detailed planning

See [model lifecycle](docs/MODEL-LIFECYCLE.md), [release planning](docs/RELEASE-PLANNING.md) and each platform's PLAN.md for independent milestones and open decisions.

For the current implementation status and next priorities, see [the handoff](docs/PROJECT-STATUS.md).

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
