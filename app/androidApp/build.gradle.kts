import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

val engineDir = rootDir.resolve("../engine").canonicalFile
val jniOut = projectDir.resolve("src/main/jniLibs")
val sdkDir = Properties().apply { rootDir.resolve("local.properties").reader().use { load(it) } }
    .getProperty("sdk.dir") ?: System.getenv("ANDROID_HOME")

val cargoBuildAndroid by tasks.registering(Exec::class) {
    group = "rust"
    description = "Builds pesto-ffi for Android ABIs with cargo-ndk"
    workingDir = engineDir
    environment("ANDROID_NDK_HOME", file(sdkDir).resolve("ndk/29.0.14206865").absolutePath)
    // Release LTO of wgpu with many parallel rustc jobs ran out of memory (rustc access violations)
    // next to the Gradle daemon on a 16 GB machine.
    environment("CARGO_BUILD_JOBS", "2")
    commandLine("cargo", "ndk", "-t", "arm64-v8a", "-t", "x86_64", "-P", "30",
        "-o", jniOut.absolutePath, "build", "-p", "pesto-ffi", "--release")
}

android {
    namespace = "pesto.app"
    compileSdk = 37
    // Lets AGP strip the engine's debug symbols when packaging (unstripped copies stay in build/).
    ndkVersion = "29.0.14206865"
    defaultConfig {
        applicationId = "pesto.app"
        minSdk = 30
        targetSdk = 34
        versionCode = 1
        versionName = "0.1.0"
    }
    sourceSets["main"].assets.srcDir(engineDir.resolve("assets"))
    // Private builds only (-PpestoPersonalBrushes=true): the owner's own brushes converted by
    // scripts/pack-my-brushes.ps1. Never in published builds.
    if (providers.gradleProperty("pestoPersonalBrushes").orNull == "true") {
        sourceSets["main"].assets.srcDir(projectDir.resolve("personal-assets"))
    }
    // One APK per ABI: arm64 for the tablet, x86_64 for the emulator.
    splits {
        abi {
            isEnable = true
            reset()
            include("arm64-v8a", "x86_64")
            isUniversalApk = false
        }
    }
    // Compress the engine library inside the APK (smaller download; extracted at install).
    // Compress the engine library and the app code inside the APK (smaller download; extracted at
    // install). Uncompressed dex was 24 of the APK's 28 MB.
    packaging {
        jniLibs { useLegacyPackaging = true }
        dex { useLegacyPackaging = true }
    }
    buildTypes {
        // Checkpoint builds (scripts/make-checkpoint.ps1): optimised and not debuggable, so drawing
        // performance matches a shipped app; signed with the debug key for sideloading.
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("debug")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_21
        targetCompatibility = JavaVersion.VERSION_21
    }
}

tasks.named("preBuild") { dependsOn(cargoBuildAndroid) }

dependencies {
    implementation(project(":shared"))
    implementation(libs.activity.compose)
}
