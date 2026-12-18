# SPDX-License-Identifier: MIT OR Apache-2.0
# The Rust core is reached through JNA, which finds Kotlin classes and fields by name.
-keep class com.sun.jna.** { *; }
-keep class * extends com.sun.jna.** { *; }
-keep class uniffi.** { *; }
-dontwarn java.awt.**
-keep class org.radiopost.radio.** { *; }
