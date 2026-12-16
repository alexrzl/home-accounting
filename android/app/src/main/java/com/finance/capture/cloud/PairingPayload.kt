package com.finance.capture.cloud

import android.util.Base64
import org.json.JSONObject

/**
 * Pairing payload (DECISIONS §10): PC генерирует QR, Android сканирует.
 * {schema_version, provider, url, root, token?, family_key_b64}. Payload секретный.
 */
data class PairingPayload(
    val schemaVersion: Int,
    val provider: String,
    val url: String,
    val root: String,
    val token: String?,
    val familyKeyB64: String,
) {
    fun toSettings(current: CloudSettings): CloudSettings = current.copy(
        provider = provider,
        url = url,
        root = root,
        token = token,
        encrypt = true,
        familyKeyB64 = familyKeyB64,
    )

    companion object {
        private val PROVIDERS = setOf("local", "webdav", "yandex")

        fun parse(json: String): PairingPayload {
            val obj = JSONObject(json)
            val schema = obj.optInt("schema_version", -1)
            require(schema == 1) { "unsupported schema_version: $schema" }

            val provider = obj.optString("provider", "")
            require(provider != "s3") {
                "S3 не поддерживается на Android; используйте WebDAV, Яндекс Диск или local"
            }
            require(provider in PROVIDERS) { "unsupported provider: $provider" }

            val familyKey = obj.optString("family_key_b64", "")
            require(familyKey.isNotBlank()) { "family_key_b64 is required" }
            require(Base64.decode(familyKey, Base64.DEFAULT).size == Hfe1.KEY_LEN) {
                "family key must be ${Hfe1.KEY_LEN} bytes"
            }

            val token = if (obj.has("token") && !obj.isNull("token")) {
                obj.getString("token")
            } else {
                null
            }

            return PairingPayload(
                schemaVersion = schema,
                provider = provider,
                url = obj.optString("url", ""),
                root = obj.optString("root", ""),
                token = token,
                familyKeyB64 = familyKey,
            )
        }
    }
}
