# RadioPost for Android

The RadioPost client for Android phones and tablets (Android 12 and up, arm64): mail over the
Internet and over the radio through a DigiRig, on FM handhelds and on HF radios with CAT. The
design is the Claude Doc *RadioPost for Android: design and feasibility*.

## Parts

- `rust/`: the crate `radiopost-android` behind UniFFI. `phone.rs` is the client (enrolment, mail
  by JMAP and SMTP, the outbox); `radio.rs` runs Aether in-process (`aetherd::daemon::run_embedded`)
  on the FM air or the HF air, keyed by the DigiRig's RTS or by CAT, with CAT carried over the
  CP2102's serial port (`CatPort`); `aprs.rs` is APRS. HF band predictions use the hf-predict
  crates with VOACAP. Its own workspace and lockfile, outside `core/`.
- `app/`: the Android app, Kotlin and Jetpack Compose.
- `engine.sh`: VOACAP for the HF predictions. It cross-builds `voacapl` 0.7.7 for arm64 (static,
  `aarch64-linux-gnu-gfortran`) into `jniLibs/arm64-v8a/libvoacapl.so`, and packs the engine's
  data tree (taken from hf-predict's pinned linux-x64 engine, which is the same data) as
  `assets/engine/itshfbc.tgz`. The app unpacks it on first use (`Engine.kt`).

## Building

Needs the Android SDK (platform 35, build tools 35), NDK 28, `cargo-ndk`, the Rust target
`aarch64-linux-android`, Gradle 8.13 or later, a JDK 17 or later, and for `engine.sh`
`gfortran-aarch64-linux-gnu`, `gcc-aarch64-linux-gnu`, autoconf and automake.

```
export ANDROID_HOME=~/android-sdk ANDROID_NDK_HOME=~/android-sdk/ndk/28.2.13676358
./build.sh
```

`build.sh` builds the engine, the library for arm64 and for the host, the Kotlin bindings, and
`app/build/outputs/apk/release/app-release.apk`. The version is `version.properties` (or
`RADIOPOST_VERSION_CODE` and `RADIOPOST_VERSION_NAME`). With `RADIOPOST_KEYSTORE` and
`RADIOPOST_KEYSTORE_PASSWORD` set the APK is signed with the release key (alias `radiopost`),
otherwise with the debug key. The release key is not in the repository; an APK signed with
another key does not install over a release.

## Releases and updates

The workflow `.github/workflows/android.yml` builds a release when `version.properties` changes
on `main`, or when run by hand. It needs the repository secrets `ANDROID_KEYSTORE_B64` (the
keystore, base64) and `ANDROID_KEYSTORE_PASSWORD`. It publishes the pre-release
`android-v<version>` with `radiopost-<version>.apk`, and points the rolling `android-beta`
release's `android.json` at it. The app reads that file at start and every six hours
(`Updater.kt`), downloads a newer APK, checks its SHA-256 and that it is signed with the same key,
and asks Android to install it.
