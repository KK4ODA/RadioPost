// SPDX-License-Identifier: MIT OR Apache-2.0
import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The release key is kept outside the repository: give its path and password in the
// environment (CI takes them from the repository's secrets), or the build is signed with the
// debug key, which no installed beta accepts as an update.
val keystore = System.getenv("RADIOPOST_KEYSTORE")
val version = Properties().also { p -> rootProject.file("version.properties").inputStream().use { p.load(it) } }

android {
    namespace = "org.radiopost.spike"
    compileSdk = 36

    defaultConfig {
        // the spike's builds (0.0.1 to 0.3.4) were org.radiopost.spike, signed with test keys
        applicationId = "org.radiopost.app"
        minSdk = 31
        targetSdk = 35
        versionCode = (System.getenv("RADIOPOST_VERSION_CODE") ?: version.getProperty("code")).toInt()
        versionName = System.getenv("RADIOPOST_VERSION_NAME") ?: version.getProperty("name")
        ndk { abiFilters += "arm64-v8a" }
    }

    signingConfigs {
        if (keystore != null) {
            create("release") {
                storeFile = file(keystore)
                storePassword = System.getenv("RADIOPOST_KEYSTORE_PASSWORD")
                keyAlias = "radiopost"
                keyPassword = System.getenv("RADIOPOST_KEYSTORE_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            // R8 drops the unused Compose icons and libraries: the APK is about a tenth as big
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = if (keystore != null) signingConfigs.getByName("release")
                else signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
    // libraries compressed in the APK: about half the download
    packaging { jniLibs { useLegacyPackaging = true } }
    lint { checkReleaseBuilds = false }
}

kotlin {
    compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) }
}

dependencies {
    implementation("net.java.dev.jna:jna:5.17.0@aar")
    implementation(platform("androidx.compose:compose-bom:2025.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.9.4")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.10.2")
    // the grant's QR code, read by ZXing's scanner (Apache-2.0): no Google services, which a
    // phone may lack and whose scanner reports its use to Google
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
}
