#!/bin/sh
# SPDX-License-Identifier: MIT OR Apache-2.0
# Builds the spike: the modem library for arm64 Android, its Kotlin bindings, then the APK.
# Needs ANDROID_HOME, ANDROID_NDK_HOME, cargo-ndk and the aarch64-linux-android target.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/rust"
cargo ndk -t arm64-v8a --platform 31 -o ../app/src/main/jniLibs build --release
cargo build --release
rm -rf ../app/src/main/java/uniffi
cargo run --release --bin uniffi-bindgen -- generate \
    --library target/release/libradiopost_android.so --language kotlin \
    --out-dir ../app/src/main/java --no-format
cd "$here"
gradle --no-daemon -q assembleRelease
ls -l app/build/outputs/apk/release/
