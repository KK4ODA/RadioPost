// SPDX-License-Identifier: MIT OR Apache-2.0
plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// The spike's signing key is kept outside the repository (it is no release key): give its
// path and passwords in the environment, or the build is signed with the debug key.
val keystore = System.getenv("SPIKE_KEYSTORE")

android {
    namespace = "org.radiopost.spike"
    compileSdk = 35

    defaultConfig {
        applicationId = "org.radiopost.spike"
        minSdk = 31
        targetSdk = 35
        versionCode = (System.getenv("SPIKE_VERSION_CODE") ?: "1").toInt()
        versionName = System.getenv("SPIKE_VERSION_NAME") ?: "0.0.1-spike"
        ndk { abiFilters += "arm64-v8a" }
    }

    signingConfigs {
        if (keystore != null) {
            create("spike") {
                storeFile = file(keystore)
                storePassword = System.getenv("SPIKE_KEYSTORE_PASSWORD")
                keyAlias = "spike"
                keyPassword = System.getenv("SPIKE_KEYSTORE_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = if (keystore != null) signingConfigs.getByName("spike")
                else signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    packaging { jniLibs { useLegacyPackaging = false } }
    lint { checkReleaseBuilds = false }
}

kotlin {
    compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) }
}

dependencies {
    implementation("net.java.dev.jna:jna:5.17.0@aar")
}
