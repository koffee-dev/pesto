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
    commandLine("cargo", "ndk", "-t", "arm64-v8a", "-t", "x86_64", "-P", "30",
        "-o", jniOut.absolutePath, "build", "-p", "pesto-ffi", "--release")
}

android {
    namespace = "pesto.app"
    compileSdk = 37
    defaultConfig {
        applicationId = "pesto.app"
        minSdk = 30
        targetSdk = 34
        versionCode = 1
        versionName = "0.1.0"
    }
    sourceSets["main"].assets.srcDir(engineDir.resolve("assets"))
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
