package com.finance.capture.cloud

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * E2E-контейнер HFE1 (Спринт 3): формат и совместимость XChaCha20-Poly1305.
 * Соответствует PC `core/src/cloud/crypto.rs` (magic + nonce24 + tag16).
 */
class Hfe1Test {

    private fun key() = FamilyKey.of(ByteArray(32) { (it + 1).toByte() })

    @Test
    fun encryptProducesHfe1ContainerAndRoundtrips() {
        val aad = "home-finance/inbox/device/batch/img_001.jpg".toByteArray()
        val plaintext = "receipt bytes".toByteArray()

        val container = Hfe1.encrypt(key(), aad, plaintext)

        assertTrue(Hfe1.isContainer(container))
        assertTrue(container.size > 4 + 24)
        assertArrayEquals(plaintext, Hfe1.decrypt(key(), aad, container))
    }

    @Test
    fun wrongAadFails() {
        val container = Hfe1.encrypt(key(), "path/a.jpg".toByteArray(), "data".toByteArray())
        var failed = false
        try {
            Hfe1.decrypt(key(), "path/b.jpg".toByteArray(), container)
        } catch (_: Exception) {
            failed = true
        }
        assertTrue(failed)
    }

    @Test
    fun tamperedContainerFails() {
        val container = Hfe1.encrypt(key(), "aad".toByteArray(), "secret".toByteArray())
        container[container.size - 1] = (container[container.size - 1].toInt() xor 0xFF).toByte()
        var failed = false
        try {
            Hfe1.decrypt(key(), "aad".toByteArray(), container)
        } catch (_: Exception) {
            failed = true
        }
        assertTrue(failed)
    }

    @Test
    fun plaintextIsNotAContainer() {
        assertFalse(Hfe1.isContainer("{\"schema_version\":1}".toByteArray()))
    }
}
