# Windows development

The first Windows slice uses Python and Tk for the interface, sounddevice for microphone capture and Cactus for transcription and proposals. It includes confirmed opening of Calculator and Notepad.

From the windows folder, use a Python version supported by the Cactus package on your machine. Install the packages in requirements.txt in a virtual environment when ready, then run `python -m needledive`.

Open Settings and download the recommended models for both roles. Alternatively, select compatible local .cact files. Model downloads use the Cactus Compute repositories on Hugging Face. The Cactus runtime may also download its engine on first use.

Click the orb to start and stop recording, or hold it and release to send. Slide away while holding to cancel. The typed command field can be used to try interpretation without microphone capture. Every supported action asks for confirmation.

Run the offline core tests with `python -B -m unittest discover -s tests`. These tests use a simulated Cactus response and do not exercise real model inference or microphone input.

## Current limits

The startup check compares available model revisions in the background. Downloads are user initiated in Settings. Custom selection supports local Cactus archives. Device audio compatibility, real inference, model update behavior and desktop accessibility still need validation on a machine with the dependencies installed.
