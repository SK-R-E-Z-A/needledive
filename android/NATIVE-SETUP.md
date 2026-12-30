# Android native setup

The Android app records mono 16 kHz PCM into a temporary WAV and can select or download models. The Cactus bridge is optional at build time and is unavailable until the native SDK is supplied.

Place a matching Cactus C API header and Android shared library in a local SDK directory:

    cactus-sdk/
      include/cactus_engine.h
      lib/arm64-v8a/libcactus_engine.so

Set the Gradle property `cactusSdkDir` to that directory when building the Android project. The optional CMake target links the JNI bridge. Install the Android SDK, NDK and CMake versions appropriate to your local Android toolchain before building. Add library directories for any other target ABIs.

Open Model settings, choose or download a model for each role, then tap the orb. The proposed settings action requires confirmation.

The native SDK, model compatibility and device recording have not been tested in this workspace.
