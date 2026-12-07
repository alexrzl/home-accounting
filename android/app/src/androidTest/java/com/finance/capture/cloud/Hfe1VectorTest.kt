package com.finance.capture.cloud

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Кросс-языковой вектор XChaCha20-Poly1305: должен совпадать с Rust
 * `core/src/cloud/crypto.rs::xchacha_vector_matches_android`.
 * Ключ 00..1f, nonce 40..57, AAD = путь файла в облаке, plaintext "finance-receipt-vector".
 */
class Hfe1VectorTest {

    @Test
    fun kotlinHfe1CiphertextMatchesRustVector() {
        val key = FamilyKey.of((0..31).map { it.toByte() }.toByteArray())
        val nonce = (0x40..0x57).map { it.toByte() }.toByteArray()
        val aad = "home-finance/inbox/dev/batch/receipt.jpg".toByteArray()
        val plaintext = "finance-receipt-vector".toByteArray()
        val expected = "b2506b11be831c3bfd91e4dbc6ec11bfe4dfceb07c2b790294a93e661cf4a2af55f60aaa1d39"

        val container = Hfe1.encryptWithNonce(key, nonce, aad, plaintext)

        assertTrue(Hfe1.isContainer(container))
        assertEquals(nonce.toList(), container.copyOfRange(4, 4 + 24).toList())

        val ciphertext = container.copyOfRange(4 + 24, container.size)
        val hex = ciphertext.joinToString("") { b -> "%02x".format(b.toInt() and 0xFF) }
        assertEquals(expected, hex)
    }
}
