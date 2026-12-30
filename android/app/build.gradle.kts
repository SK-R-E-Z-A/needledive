plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}
android {
    namespace = "com.needledive.android"
    compileSdk = 35
    defaultConfig {
        applicationId = "com.needledive.android"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1"
    }
}

val cactusSdkDir = providers.gradleProperty("cactusSdkDir").orNull
if (cactusSdkDir != null) {
    android {
        defaultConfig {
            externalNativeBuild {
                cmake { arguments += "-DCACTUS_SDK_DIR=$cactusSdkDir" }
            }
        }
        externalNativeBuild {
            cmake { path = file("src/main/cpp/CMakeLists.txt") }
        }
    }
}