# RadioPost for Android: the phase 0 spike

A one-screen test app that answers the design's open questions on real hardware before any of
the real app is written: does a tablet see a DigiRig Lite, can it key the radio through the
CM108's GPIO, does sound go out and come in on the DigiRig and nowhere else, does Aether FM's
modem keep up on the tablet's processor, and do Aether FM beacons cross both ways with a home
Aether FM station. The design is the Claude Doc *RadioPost for Android: design and feasibility*
(phase 0).

It is a spike: thrown away once its answers are in. Nothing here is RadioPost's protocol.

## Parts

- `rust/`: the crate `radiopost-android`, Aether FM's transmitter and receiver
  (`aether-phy-fm` and `aether-link` from `KK4ODA/aether-hf` at a pinned commit) behind UniFFI.
  It renders a beacon or a tone, finds and decodes Aether FM frames in 48 kHz audio as the FM
  air does, and times rendering and decoding against real time (`bench`). Audio crosses to
  Kotlin as little-endian 32-bit floats in a byte array. Its own workspace and lockfile, outside
  `core/`. `cargo test --release` runs a beacon through the receiver and the benchmark.
- `app/`: the Android app, Kotlin with plain views (no AndroidX). `Keyer.kt` sends the CM108's
  HID output report (GPIO3, the report Aether's desktop sends) by a USB control transfer, three
  ways, since which one Android allows is a finding. `Audio.kt` plays and records 48 kHz float
  audio pinned to the USB device (`setPreferredDevice`), feeds the receiver on a thread of its
  own, and keeps a 16-bit WAV of what it heard.

## Building

Needs the Android SDK (platform 35, build tools 35), NDK 28, `cargo-ndk`, the Rust target
`aarch64-linux-android`, Gradle 8.13 or later and a JDK 17 or later.

```
export ANDROID_HOME=~/android-sdk ANDROID_NDK_HOME=~/android-sdk/ndk/28.2.13676358
./build.sh
```

`build.sh` builds the library for arm64 and for the host, writes the Kotlin bindings from the
host library (UniFFI's library mode), and builds `app/build/outputs/apk/release/app-release.apk`.
With `SPIKE_KEYSTORE` and `SPIKE_KEYSTORE_PASSWORD` set it is signed with that key (alias
`spike`), otherwise with the debug key. Builds signed with one key install over each other. The
spike's key is not in the repository and is not a release key.

## The tests on a tablet

Put the radio on a quiet simplex channel the home Aether FM station uses, with a dummy load or a
low power setting for the keying tests.

1. Install the APK. Turn on Do Not Disturb, and set the tablet's media volume to the top (the
   **Transmit level** slider sets the level).
2. Plug the DigiRig Lite into the tablet (through the charge hub if used) and the radio cable
   into the DigiRig. Open the app. Allow USB access when asked, and the microphone (it is the
   DigiRig's input).
3. **List USB and audio**: the report shows the CM108's interfaces and whether the USB audio
   input and output are there.
4. **Keying**: with the first method, press **Key 2 s** and watch the radio's transmit light.
   If it does not key, try the second and third methods. Note which one keys.
5. **Tone 1 kHz, 3 s, keyed**: listen on a second radio. The tone should be clean, with no
   tablet sounds in it. Move the slider and try again to find a level that does not distort.
6. **Listen**: with the squelch closed, the receive level sits low; open the squelch and watch it
   rise on the hiss. Have the home station send an Aether FM beacon: it should appear under
   **Frames heard** as `beacon` with its callsign, decoded.
7. **Send Aether FM beacon** with your callsign and an SSID: the home station's heard list
   should show it.
8. **Run benchmark**: each rung's line says how much of real time the receiver used. Under 100 %
   keeps up.
9. **Copy report** or **Share report**, and send it. The recordings are WAV files in the app's
   folder (`Android/data/org.radiopost.spike/files`).
