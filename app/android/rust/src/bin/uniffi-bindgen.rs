// SPDX-License-Identifier: MIT OR Apache-2.0
//! Writes the Kotlin bindings from the built library (UniFFI's library mode).

fn main() {
    uniffi::uniffi_bindgen_main();
}
