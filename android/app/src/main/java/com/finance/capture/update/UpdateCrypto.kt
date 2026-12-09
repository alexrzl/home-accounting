package com.finance.capture.update

import org.bouncycastle.crypto.params.Ed25519PublicKeyParameters
import org.bouncycastle.crypto.signers.Ed25519Signer
import java.security.MessageDigest
import java.util.Base64

/**
 * Криптография обновления (FR-AND-07): sha256 (hex) и проверка Ed25519-подписи
 * через BouncyCastle. Специфика вынесена сюда, чтобы JVM-тесты могли проверять
 * проверку подписи с тестовым ключом без Android-зависимостей.
 */
object UpdateCrypto {

    /** sha256 от байтов в виде 64-символьной hex-строки (строчные). */
    fun sha256Hex(bytes: ByteArray): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(bytes)
        return digest.joinToString("") { "%02x".format(it.toInt() and 0xff) }
    }

    /** Проверка Ed25519-подписи (base64, 64 байта) над байтами APK. */
    fun verifySignature(bytes: ByteArray, signatureB64: String, pubkeyHex: String): Boolean {
        val signer = verifier(pubkeyHex) ?: return false
        val sig = try {
            Base64.getDecoder().decode(signatureB64.trim())
        } catch (e: IllegalArgumentException) {
            return false
        }
        if (sig.size != 64) return false
        signer.update(bytes, 0, bytes.size)
        return signer.verifySignature(sig)
    }

    /**
     * Сингер в режиме проверки подписи; `null`, если pubkey некорректен (не hex / не 32 байта).
     * Используется и для поточной проверки скачиваемого APK (update по чанкам).
     */
    fun verifier(pubkeyHex: String): Ed25519Signer? {
        val pub = hexDecode(pubkeyHex) ?: return null
        if (pub.size != 32) return null
        val signer = Ed25519Signer()
        signer.init(false, Ed25519PublicKeyParameters(pub, 0))
        return signer
    }

    /** Декодирует hex-строку в байты; `null` при невалидном hex или нечётной длине. */
    fun hexDecode(hex: String): ByteArray? {
        val trimmed = hex.trim()
        if (trimmed.isEmpty() || trimmed.length % 2 != 0) return null
        val out = ByteArray(trimmed.length / 2)
        for (i in out.indices) {
            val hi = Character.digit(trimmed[i * 2], 16)
            val lo = Character.digit(trimmed[i * 2 + 1], 16)
            if (hi < 0 || lo < 0) return null
            out[i] = ((hi shl 4) or lo).toByte()
        }
        return out
    }
}
