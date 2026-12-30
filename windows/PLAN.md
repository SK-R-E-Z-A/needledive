# Windows implementation plan

This plan belongs only to the Windows version. Other platform versions have independent plans and releases.

## 1. Define scope

- [ ] Select initial tasks and document expected results.
- [ ] List Windows capability limits and confirmation needs.
- [ ] Agree on the supported operating system versions.

## 2. Verify model requirements

- [ ] Confirm Whistle and Needle availability and integration requirements.
- [ ] Plan separate model downloads, startup update checks and compatible alternatives.
- [ ] Define missing-model, download-failure and selection states.

## 3. Design the experience

Define desktop window behavior, mouse and keyboard activation, microphone input selection and Windows permission experiences. Decide whether the app remains visible or uses a background entry point.

Implemented in the Rust prototype: a single corner orb (transparent, borderless, drag-to-snap corners, native right-click menu, solid-badge fallback) plus a tray-only background mode, with start-in Full window / Floating orb / Background settings. Visual verification on the device remains.

- [ ] Describe the orb, transcript, history, settings and confirmation flow.
- [ ] Document permission denial, cancellation and action failure.
- [ ] Review light and dark themes and accessible interaction.

## 4. Future implementation

- [ ] Implement Windows audio capture and model integration.
- [ ] Implement approved native actions and result presentation.
- [ ] Complete the Windows interface and model management experience.

## 5. Validate independently

- [ ] Exercise supported tasks on the target platform.
- [ ] Check first use, custom models, interruptions and failed updates.
- [ ] Record limitations and assess release readiness.

See [model lifecycle](../docs/MODEL-LIFECYCLE.md) and [release planning](../docs/RELEASE-PLANNING.md).
