package com.finance.capture.cloud

import org.bouncycastle.crypto.modes.XChaCha20Poly1305
import org.bouncycastle.crypto.params.AEADParameters
import org.bouncycastle.crypto.params.KeyParameter
import java.security.SecureRandom

/**
 * E2E-контейнер `HFE1` (DECISIONS §10): magic(4B) + nonce(24B) + XChaCha20-Poly1305 ciphertext+tag.
 * AAD = нормализованный путь файла относительно корня облака (тот же, что у PC EncryptedProvider).
 * BouncyCastle XChaCha20Poly1305 реализует draft-irtf-cfrg-xchacha §2.4 — совместимо с Rust
 * `chacha20poly1305::XChaCha20Poly1305`.
 */
object Hfe1 {

    val MAGIC: ByteArray = byteArrayOf(0x48, 0x46, 0x45, 0x31) // "HFE1"
    const val NONCE_LEN = 24
    const val KEY_LEN = 32
    private const val TAG_BITS = 128
    private val random = SecureRandom()

    fun isContainer(data: ByteArray): Boolean =
        data.size >= MAGIC.size && data.copyOfRange(0, MAGIC.size).contentEquals(MAGIC)

    fun encrypt(key: FamilyKey, aad: ByteArray, plaintext: ByteArray): ByteArray {
        val nonce = ByteArray(NONCE_LEN).also { random.nextBytes(it) }
        return encryptWithNonce(key, nonce, aad, plaintext)
    }

    /**
     * Детерминированное шифрование с данным nonce — только для кросс-языкового
     * тест-вектора (совпадает с Rust `xchacha_vector_matches_android`).
     */
    internal fun encryptWithNonce(
        key: FamilyKey,
        nonce: ByteArray,
        aad: ByteArray,
        plaintext: ByteArray,
    ): ByteArray {
        require(nonce.size == NONCE_LEN) { "nonce must be $NONCE_LEN bytes" }
        val cipher = XChaCha20Poly1305()
        cipher.init(true, AEADParameters(KeyParameter(key.bytes()), TAG_BITS, nonce, aad))

        val out = ByteArray(cipher.getOutputSize(plaintext.size))
        var len = cipher.processBytes(plaintext, 0, plaintext.size, out, 0)
        len += cipher.doFinal(out, len)

        val container = ByteArray(MAGIC.size + NONCE_LEN + len)
        MAGIC.copyInto(container, 0)
        nonce.copyInto(container, MAGIC.size)
        out.copyInto(container, MAGIC.size + NONCE_LEN, 0, len)
        return container
    }

    fun decrypt(key: FamilyKey, aad: ByteArray, container: ByteArray): ByteArray {
        require(container.size > MAGIC.size + NONCE_LEN + TAG_BITS / 8) {
            "truncated HFE1 container"
        }
        require(isContainer(container)) { "bad HFE1 magic" }

        val nonce = container.copyOfRange(MAGIC.size, MAGIC.size + NONCE_LEN)
        val cipherText = container.copyOfRange(MAGIC.size + NONCE_LEN, container.size)

        val cipher = XChaCha20Poly1305()
        cipher.init(false, AEADParameters(KeyParameter(key.bytes()), TAG_BITS, nonce, aad))
        val out = ByteArray(cipher.getOutputSize(cipherText.size))
        var len = cipher.processBytes(cipherText, 0, cipherText.size, out, 0)
        len += cipher.doFinal(out, len)
        return out.copyOf(len)
    }
}
