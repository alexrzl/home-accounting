package com.finance.capture.update

import com.finance.capture.BuildConfig
import org.bouncycastle.crypto.params.Ed25519PrivateKeyParameters
import org.bouncycastle.crypto.signers.Ed25519Signer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.SecureRandom
import java.util.Base64

/** JVM-тест sha256 и Ed25519-подписи (с тестовым ключом + отказ на неверной подписи). */
class UpdateCryptoTest {

    @Test
    fun sha256IsHex64() {
        val hash = UpdateCrypto.sha256Hex("abc".toByteArray())
        assertEquals(64, hash.length)
        assertTrue(hash.all { it in '0'..'9' || it in 'a'..'f' })
        assertEquals("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", hash)
    }

    @Test
    fun correctSignatureVerifiesWithMatchingKey() {
        val data = "finance-apk".toByteArray()
        val (pubkeyHex, signatureB64) = sign(data)
        assertTrue(UpdateCrypto.verifySignature(data, signatureB64, pubkeyHex))
    }

    @Test
    fun tamperedDataIsRejected() {
        val (pubkeyHex, signatureB64) = sign("finance-apk".toByteArray())
        assertFalse(UpdateCrypto.verifySignature("tampered".toByteArray(), signatureB64, pubkeyHex))
    }

    @Test
    fun appConstantPubkeyRejectsForeignSignature() {
        // Подпись сгенерирована случайным тестовым ключом, а не ключом приложения.
        val data = "finance-apk".toByteArray()
        val (_, signatureB64) = sign(data)
        assertFalse(UpdateCrypto.verifySignature(data, signatureB64, BuildConfig.UPDATE_PUBKEY_HEX))
    }

    @Test
    fun invalidBase64SignatureIsRejected() {
        val data = "x".toByteArray()
        val (pubkeyHex, _) = sign(data)
        assertFalse(UpdateCrypto.verifySignature(data, "!!!not-base64!!!", pubkeyHex))
    }

    /** Генерирует Ed25519-ключ, подписывает данные и возвращает (pubkeyHex, signatureB64). */
    private fun sign(data: ByteArray): Pair<String, String> {
        val privateKey = Ed25519PrivateKeyParameters(SecureRandom())
        val pubkeyHex = privateKey.generatePublicKey().encoded
            .joinToString("") { "%02x".format(it.toInt() and 0xff) }
        val signer = Ed25519Signer()
        signer.init(true, privateKey)
        signer.update(data, 0, data.size)
        val signatureB64 = Base64.getEncoder().encodeToString(signer.generateSignature())
        return pubkeyHex to signatureB64
    }
}
