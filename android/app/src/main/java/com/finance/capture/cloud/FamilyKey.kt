package com.finance.capture.cloud

import android.util.Base64

/** Семейный ключ E2E (32B), приходит в pairing QR в base64. */
class FamilyKey private constructor(private val bytes: ByteArray) {

    fun bytes(): ByteArray = bytes.copyOf()

    companion object {
        fun fromBase64(encoded: String): FamilyKey {
            val decoded = Base64.decode(encoded, Base64.DEFAULT)
            require(decoded.size == Hfe1.KEY_LEN) {
                "family key must be ${Hfe1.KEY_LEN} bytes, got ${decoded.size}"
            }
            return FamilyKey(decoded)
        }

        fun of(bytes: ByteArray): FamilyKey {
            require(bytes.size == Hfe1.KEY_LEN) {
                "family key must be ${Hfe1.KEY_LEN} bytes, got ${bytes.size}"
            }
            return FamilyKey(bytes.copyOf())
        }
    }
}
