# macOS guide

- Swift package entry — `Sources/NeedleDiveMac/NeedleDiveApp.swift`.
- Recording — `VoiceRecorder.swift`; model preferences/downloads — `VoiceModels.swift`; conditional inference — `CactusVoice.swift`.
- Package configuration and logo resource are local to this version. Microphone usage text is in `Support/Info.plist`.

See [NATIVE-SETUP.md](NATIVE-SETUP.md) for the optional Cactus XCFramework location. On a Mac, `swift build` checks the package and `swift run NeedleDiveMac` launches the prototype. Without the framework, inference reports unavailable. Native build and microphone behavior remain unverified.
