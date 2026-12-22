// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.mail

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * A password (the mail's, or the Winlink account's under another [name]), kept encrypted under a
 * key in the Android Keystore.
 *
 * The key never leaves the Keystore (on most phones, its secure hardware); the file holds only
 * the AES-GCM ciphertext and its nonce. The Rust core never stores the password: the app hands
 * it over for each call that needs the mail server.
 */
class Secrets(context: Context, private val name: String = KEY) {
    private val prefs = context.getSharedPreferences("secrets", Context.MODE_PRIVATE)

    fun password(): String? {
        val text = prefs.getString(name, null) ?: return null
        return try {
            val all = Base64.decode(text, Base64.NO_WRAP)
            val cipher = Cipher.getInstance(CIPHER)
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, all, 0, NONCE))
            String(cipher.doFinal(all, NONCE, all.size - NONCE), Charsets.UTF_8)
        } catch (e: Exception) {
            null // a key lost (the phone's lock screen removed, a restore): ask again
        }
    }

    fun keep(password: String) {
        val cipher = Cipher.getInstance(CIPHER)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val sealed = cipher.iv + cipher.doFinal(password.toByteArray(Charsets.UTF_8))
        prefs.edit().putString(name, Base64.encodeToString(sealed, Base64.NO_WRAP)).apply()
    }

    fun forget() {
        prefs.edit().remove(name).apply()
    }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }

    private companion object {
        const val ALIAS = "radiopost-mail"
        const val KEY = "mail-password"
        const val CIPHER = "AES/GCM/NoPadding"
        const val NONCE = 12
    }
}
