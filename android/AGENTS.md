# Android guide

- Activity — `app/src/main/java/com/needledive/android/MainActivity.kt`.
- Capture — `AudioCapture.kt`; models — `ModelStore.kt`; inference — `CactusBridge.kt` and `app/src/main/cpp/`.
- Gradle configuration is in this directory and `app/`. The manifest and logo are under `app/src/main/`.

See [NATIVE-SETUP.md](NATIVE-SETUP.md) for the optional `cactusSdkDir` Gradle property, SDK layout and JNI bridge. On a configured Android machine, run `gradle :app:assembleDebug` from this directory. Without the native library, inference reports unavailable. The Android build and device flow remain unverified.
