import org.jetbrains.compose.desktop.application.dsl.TargetFormat

plugins {
    alias(libs.plugins.kotlin.multiplatform)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.compose.mpp)
    alias(libs.plugins.android.kmp.library)
}

val engineDir = rootDir.resolve("../engine").canonicalFile
val desktopNativeDir = engineDir.resolve("target/debug")

val cargoBuildDesktop by tasks.registering(Exec::class) {
    group = "rust"
    description = "Builds pesto-ffi for the desktop JVM"
    workingDir = engineDir
    commandLine("cargo", "build", "-p", "pesto-ffi")
}

kotlin {
    jvmToolchain(21)

    androidLibrary {
        namespace = "pesto.shared"
        compileSdk = 37
        minSdk = 30
        withHostTestBuilder {}.configure { isIncludeAndroidResources = true }
    }
    jvm("desktop")

    applyDefaultHierarchyTemplate()

    sourceSets {
        val jvmShared by creating { dependsOn(commonMain.get()) }
        androidMain.get().dependsOn(jvmShared)
        val desktopMain by getting { dependsOn(jvmShared) }

        commonMain.dependencies {
            implementation(compose.runtime)
            implementation(compose.foundation)
            implementation(compose.material3)
            implementation(compose.ui)
            implementation(compose.components.resources)
            implementation(libs.coroutines.core)
            implementation(libs.serialization.json)
        }
        commonTest.dependencies {
            implementation(kotlin("test"))
        }
        androidMain.dependencies {
            implementation(libs.activity.compose)
            implementation(libs.motionprediction)
        }
        desktopMain.dependencies {
            implementation(compose.desktop.currentOs)
            implementation(libs.coroutines.swing)
            implementation(libs.jna.platform)
        }
        val androidHostTest by getting {
            dependencies {
                implementation(kotlin("test-junit"))
                implementation(libs.robolectric)
            }
        }
        val desktopTest by getting {
            dependencies {
                implementation(kotlin("test-junit"))
                @OptIn(org.jetbrains.compose.ExperimentalComposeLibrary::class)
                implementation(compose.uiTest)
            }
        }
    }
}

tasks.withType<Test>().configureEach {
    if (name.contains("desktop", ignoreCase = true)) {
        dependsOn(cargoBuildDesktop)
        systemProperty("java.library.path", desktopNativeDir.absolutePath)
    }
}

compose.resources {
    packageOfResClass = "pesto.res"
    publicResClass = false
}

compose.desktop {
    application {
        mainClass = "pesto.MainKt"
        jvmArgs += "-Djava.library.path=${desktopNativeDir.absolutePath}"
        nativeDistributions {
            targetFormats(TargetFormat.Msi)
            packageName = "Pesto"
            packageVersion = "1.0.0"
        }
    }
}
tasks.matching { it.name == "run" }.configureEach { dependsOn(cargoBuildDesktop) }
