# Roadmap

All implementation work is planned. Track progress for each version independently. The ordering below expresses dependencies and does not require one platform to wait for another.

## 1. Shared planning

- [ ] Select initial tasks and expected outcomes.
- [ ] Define neutral proposals, confirmations and results.
- [ ] Record decisions and open questions in [DECISIONS.md](docs/DECISIONS.md).

## 2. Verify platform requirements

- [ ] Windows — confirm Cactus availability and native integration requirements.
- [ ] macOS — confirm Cactus availability and native integration requirements.
- [ ] Android — confirm Cactus availability and native integration requirements.
- [ ] iPhone — confirm Cactus availability and native integration requirements.

## 3. Windows version

- [ ] Plan Windows audio capture and permission experience.
- [ ] Integrate Whistle and Needle in the Windows version.
- [ ] Implement approved Windows actions and the desktop UI.
- [ ] Validate Windows tasks, cancellation and error states.

## 4. macOS version

- [ ] Plan macOS audio capture and permission experience.
- [ ] Integrate Whistle and Needle in the macOS version.
- [ ] Implement approved macOS actions and the desktop UI.
- [ ] Validate macOS tasks, cancellation and error states.

## 5. Android version

- [ ] Plan Android audio capture and permission experience.
- [ ] Integrate Whistle and Needle in the Android version.
- [ ] Implement approved Android actions and the mobile UI.
- [ ] Validate Android tasks, cancellation and error states.

## 6. iPhone version

- [ ] Plan iPhone audio capture and permission experience.
- [ ] Integrate Whistle and Needle in the iPhone version.
- [ ] Implement approved iOS actions and the mobile UI.
- [ ] Validate iPhone tasks, cancellation and error states.

## 7. Independent release readiness

- [ ] Windows — record supported tasks and known limitations.
- [ ] macOS — record supported tasks and known limitations.
- [ ] Android — record supported tasks and known limitations.
- [ ] iPhone — record supported tasks and known limitations.

A version is ready when its agreed tasks work on its target platform and its remaining limitations are documented. Keep release decisions independent.

## Planning references

- [Model lifecycle](docs/MODEL-LIFECYCLE.md) describes first use, updates and model selection.
- [Release planning](docs/RELEASE-PLANNING.md) lists validation scenarios and readiness criteria.
- [Windows plan](windows/PLAN.md)
- [macOS plan](macos/PLAN.md)
- [Android plan](android/PLAN.md)
- [iPhone plan](ios/PLAN.md)


## Windows-first implementation checkpoint

The [Rust prototype](windows/rust-app/README.md) is the current Windows path. It includes voice capture with tunable pause detection, opt-in wake-word (`"Hey Needledive"` / `"Hey Needle"`) and continuous listening, local Whistle/Needle calls with filler stripping and environment-aware voice corrections, open/close/resize window control, Windows UI Automation (inspect, click, type), user-initiated OCR, an optional VLM adapter with a first-run setup screen, categorized project memory with dedup and subsumption compaction, opt-in project-scoped routine learning across repeatable actions, three autonomy levels, and a basic text editor.

The Windows app now has a single corner orb (transparent, borderless, drag-to-snap between screen corners, native right-click menu, solid-badge fallback) plus a hidden background-only tray mode with start-in Full / Orb / Background settings. Next milestones remain real-device testing of the orb/background mode and new actions with Qwen2.5-VL screen description, refining microphone/wake-word accuracy, and a phone companion with live task and memory synchronization (plus optional hosted sync / VLM quotas). Portable memory JSON is available for manual transfer today.

The earlier platform checklists above remain planning references. Windows is the first target. Android uses Kotlin and Apple versions use Swift.
