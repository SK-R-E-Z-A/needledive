# Model roles

## Recommended defaults

NeedleDive recommends Cactus Whistle for speech-to-text and Cactus Needle for command interpretation. These are the default selections for their respective roles. See [Cactus Compute](https://cactuscompute.com/) for the project reference.

## User choice

Users should be able to select compatible alternatives for either role independently and return to the recommended pair. Document the expected input and output for each role so each platform can determine whether a selected model fits.

## Distribution and updates

Keep model downloads separate from the application package. The intended experience checks for updates at startup and offers the user a way to obtain updates. Automatic downloads, network preferences, storage limits and the behavior when an update fails still need a final policy.

Verify the actual model distribution sources and availability per platform before specifying download locations. GitHub is a proposed source pending verification.

## Ownership

Windows, macOS, Android and iPhone each own their model installation, selection, storage and update experience. This document defines neutral roles and expectations only.
