# macOS native setup

Open Package.swift in Xcode on a Mac. The Swift package includes microphone usage text in the executable's information section.

To enable inference, place the matching Cactus macOS XCFramework at `Frameworks/cactus-macos.xcframework`. The package detects it on the next package resolution. The framework must expose the module `cactus` and the C API symbols used in CactusVoice.swift.

Use Settings to download recommended models or select local archives. The settings proposal requires confirmation.

A distributable macOS app bundle and its microphone permission behavior still need validation. No Apple toolchain or Cactus framework was available in this workspace.
