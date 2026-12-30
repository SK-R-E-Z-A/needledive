# iPhone guide

- Xcode project — `NeedleDive.xcodeproj`; app entry — `NeedleDive/NeedleDiveApp.swift`.
- Recording — `NeedleDive/VoiceRecorder.swift`; models — `NeedleDive/VoiceModels.swift`; conditional inference — `NeedleDive/CactusVoice.swift`.
- Icons are in `NeedleDive/Assets.xcassets`. Microphone usage text is in `NeedleDive/Info.plist`.

See [NATIVE-SETUP.md](NATIVE-SETUP.md) for adding the matching Cactus XCFramework to the Xcode target. On a Mac, open the project in Xcode and build for an iPhone simulator. Without the framework, inference reports unavailable. The Apple build and device flow remain unverified.
