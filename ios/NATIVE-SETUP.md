# iPhone native setup

Open NeedleDive.xcodeproj in Xcode on a Mac. The app includes a microphone usage description and records temporary WAV files.

To enable inference, add the matching Cactus iOS XCFramework to the app target in Xcode and configure it for embedding as required by the framework. The Swift adapter expects the module name `cactus` and the C API symbols in CactusVoice.swift. Without the framework the app displays an unavailable message when processing.

Use the gear to download recommended models or import compatible local files. The settings proposal requires user confirmation.

The project and framework integration have not been built or tested on an Apple device in this workspace.
