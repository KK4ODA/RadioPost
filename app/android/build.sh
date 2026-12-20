#!/bin/sh
# SPDX-License-Identifier: MIT OR Apache-2.0
# Builds the app: VOACAP for the HF predictions, the Rust library for arm64 Android, its Kotlin bindings, then the APK.
# Needs ANDROID_HOME, ANDROID_NDK_HOME, cargo-ndk and the aarch64-linux-android target.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
sh "$here/engine.sh"
cd "$here/rust"
cargo ndk -t arm64-v8a --platform 31 -o ../app/src/main/jniLibs build --release
# symbols off the phone's copy only: the bindings are read from the host library's
"$(ls "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-strip | head -1)" \
    --strip-unneeded ../app/src/main/jniLibs/arm64-v8a/libradiopost_android.so
cargo build --release
rm -rf ../app/src/main/java/uniffi
cargo run --release --bin uniffi-bindgen -- generate \
    --library target/release/libradiopost_android.so --language kotlin \
    --out-dir ../app/src/main/java --no-format
cd "$here"
gradle --no-daemon -q assembleRelease
ls -l app/build/outputs/apk/release/
