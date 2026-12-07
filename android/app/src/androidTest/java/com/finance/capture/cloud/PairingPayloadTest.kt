package com.finance.capture.cloud

import android.util.Base64
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Pairing payload (DECISIONS §10): разбор и валидация QR от PC. */
class PairingPayloadTest {

    private val keyB64 = Base64.encodeToString(ByteArray(32) { 7 }, Base64.NO_WRAP)

    private fun json(
        token: String? = "user:pass",
        provider: String = "webdav",
        key: String = keyB64,
    ): String {
        val tokenPart = if (token == null) "" else "\"token\":\"$token\","
        return "{\"schema_version\":1,\"provider\":\"$provider\"," +
            "\"url\":\"https://disk.example/webdav\",\"root\":\"finance\"," +
            tokenPart + "\"family_key_b64\":\"$key\"}"
    }

    @Test
    fun parsesValidPayload() {
        val payload = PairingPayload.parse(json())

        assertEquals(1, payload.schemaVersion)
        assertEquals("webdav", payload.provider)
        assertEquals("https://disk.example/webdav", payload.url)
        assertEquals("finance", payload.root)
        assertEquals("user:pass", payload.token)
        assertEquals(keyB64, payload.familyKeyB64)
    }

    @Test
    fun tokenMayBeOmitted() {
        val payload = PairingPayload.parse(json(token = null))
        assertNull(payload.token)
    }

    @Test
    fun rejectsUnsupportedSchema() {
        var failed = false
        try {
            PairingPayload.parse(json().replace("\"schema_version\":1", "\"schema_version\":2"))
        } catch (_: Exception) {
            failed = true
        }
        assertTrue(failed)
    }

    @Test
    fun rejectsShortFamilyKey() {
        val shortKey = Base64.encodeToString(ByteArray(16), Base64.NO_WRAP)
        var failed = false
        try {
            PairingPayload.parse(json(key = shortKey))
        } catch (_: Exception) {
            failed = true
        }
        assertTrue(failed)
    }

    @Test
    fun rejectsS3Provider() {
        var failed = false
        try {
            PairingPayload.parse(json(provider = "s3"))
        } catch (_: Exception) {
            failed = true
        }
        assertTrue(failed)
    }

    @Test
    fun toSettingsEnablesE2eAndKeepsDeviceId() {
        val current = CloudSettings(
            provider = "local",
            url = "",
            root = "",
            token = null,
            encrypt = false,
            deviceId = "device-1",
            memberId = "member-1",
        )
        val settings = PairingPayload.parse(json()).toSettings(current)

        assertEquals("webdav", settings.provider)
        assertTrue(settings.encrypt)
        assertEquals("device-1", settings.deviceId)
        assertEquals("member-1", settings.memberId)
        assertEquals(keyB64, settings.familyKeyB64)
    }
}
