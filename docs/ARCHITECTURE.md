# Architecture

## Independent versions

NeedleDive has four independently owned versions in [windows](../windows/README.md), [macos](../macos/README.md), [android](../android/README.md) and [ios](../ios/README.md). Each owns its audio capture, Cactus adapter, action execution, permission experience and UI.

## Interaction flow

1. The user initiates microphone capture.
2. Whistle transcribes speech.
3. Needle proposes a task and arguments from the transcript.
4. The current version checks task support and determines whether confirmation is needed.
5. The user reviews and confirms when required.
6. That version invokes its native action and displays the outcome.

## Ownership rules

- Keep platform APIs, lifecycle behavior, permission prompts and UI details in the matching platform folder.
- Keep [shared](../shared/README.md) limited to platform-neutral reference contracts and examples.
- Do not make one version depend on another version's implementation or copy platform-specific assumptions into shared contracts.
- Document differences in each platform's folder. A task may be unavailable on a particular platform.
- Each version can be planned, tested and released independently.

## Future verification

Verify Cactus availability and integration requirements for each target. Document lifecycle behavior, capability differences and outcomes separately. Model output is a proposal and does not authorize execution.
