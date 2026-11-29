# Pesto

Personal Android-first drawing app modelled on Adobe Fresco. Compose Multiplatform UI (Android + Windows
desktop) over a Rust/wgpu engine. See `docs/superpowers/specs/` for designs and `docs/research/` for the
Fresco reference inventory.

## Layout
- `engine/` — Cargo workspace: `pesto-engine` (core), `pesto-ffi` (JNI cdylib), `pesto-replay` (CLI).
- `app/` — Gradle: `:shared` (KMP: commonMain, jvmShared, androidMain, desktopMain) and `:androidApp`.
- `scripts/gw` — runs the Gradle wrapper with the project JDK.

## Toolchain (installed 2026-11-29)
- Rust 1.98.0 + targets `aarch64-linux-android`, `x86_64-linux-android`; cargo-ndk 4.1.2
- JDK: Microsoft OpenJDK 21.0.13.1 (portable, `%USERPROFILE%\.jdks\jdk-21.0.13.1+2`)
- Gradle 9.9.3, AGP 9.5.3, Kotlin 2.4.21, Compose Multiplatform 1.12.2
- Android SDK platform 37, NDK 29.0.14206865, minSdk 30, targetSdk 34

## Common commands
```
scripts/gw :shared:desktopTest           # desktop/JVM tests (builds the Rust dll first)
scripts/gw :shared:run                   # run the desktop app
scripts/gw :androidApp:assembleDebug     # APK with arm64-v8a + x86_64 engine
cd engine && cargo test --workspace      # engine tests
```
