# Model lifecycle

## Direction

Recommend Whistle for speech-to-text and Needle for command interpretation. Download models separately from the application. Let users choose compatible alternatives for either role and restore the recommended selection.

## First use

1. Show the recommended pair and explain that downloads are needed.
2. Display download size when known and ask the user to start the download.
3. Show progress and allow cancellation.
4. Make each role available when its selected model is ready.
5. Explain any missing model or failed download and offer a retry.

## Startup checks

Open the app without waiting for an update check. Check the configured source for newer versions of installed models. Show available updates and let users choose when to download. Automatic download preferences remain a decision to finalize.

If a check fails, keep the installed model available and show a quiet status. Plan to retain the previous working version until the replacement is ready. Define the exact recovery and storage behavior before implementation.

## Custom selection

Present speech-to-text and command interpretation separately. Explain compatibility and required input and output expectations. Allow switching to an installed compatible model or returning to the recommended pair. Changing a selection during an active task should wait until the task ends.

## Open decisions

- Verify model distribution sources and availability on each platform.
- Decide whether startup checks can be disabled and how often to check.
- Decide automatic download defaults and metered connection behavior.
- Define supported model formats, storage limits and removal behavior.
- Determine which alternatives meet each role's expectations.

## Ownership

Each platform owns its installation, storage, preferences and download experience. The shared model reference defines role meanings. Record platform differences in the corresponding cactus folder.

## References

- [Cactus Python API](https://www.cactuscompute.com/blog/needle-python-docs)
- [Cactus source](https://github.com/cactus-compute/cactus)
- [Whistle model](https://huggingface.co/Cactus-Compute/whistle)
- [Needle 3 model](https://huggingface.co/Cactus-Compute/needle3)