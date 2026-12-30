# Release planning

## Independent releases

Windows, macOS, Android and iPhone each have their own readiness checklist. A release on one platform does not imply readiness on another. Keep platform-specific implementation and testing within the matching folder.

## Planning checklist for each version

- [ ] Agree on the supported task list and expected outcomes.
- [ ] Verify Whistle and Needle availability and integration requirements.
- [ ] Define first-use model downloads and custom model selection.
- [ ] Define microphone access, interruption and cancellation behavior.
- [ ] Describe native actions and when confirmation is needed.
- [ ] Review the orb, transcript, history, settings and error states.
- [ ] Plan accessibility and theme checks for the target platform.
- [ ] Record limitations and agree on release criteria.

## Validation scenarios

For each supported task, describe the spoken request, expected proposal, confirmation behavior and visible result. Include unclear speech, unsupported requests, denied microphone access, canceled capture, missing models and failed downloads.

## Release record

For each version, record its supported operating system versions, task catalog, model choices, known limitations and outstanding issues. Select release dates after the scope and integration requirements are understood.
