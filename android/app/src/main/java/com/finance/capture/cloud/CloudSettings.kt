package com.finance.capture.cloud

import android.content.Context
import android.content.SharedPreferences
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import java.util.UUID

/**
 * Настройки облака (Спринт 3). Не секретные поля — в обычный SharedPreferences,
 * token и семейный ключ E2E — в EncryptedSharedPreferences (master key в Android Keystore).
 */
data class CloudSettings(
    val provider: String,
    val url: String,
    val root: String,
    val token: String?,
    val encrypt: Boolean,
    val deviceId: String,
    val memberId: String,
    val familyKeyB64: String? = null,
) {
    /** WebDAV/S3 — всегда E2E; local — только по флагу (DECISIONS §10). */
    val encryptionRequired: Boolean
        get() = provider != CloudSettingsStore.PROVIDER_LOCAL || encrypt

    /** Не печатаем секреты при случайном логировании/отладке. */
    override fun toString(): String =
        "CloudSettings(provider=$provider, url=$url, root=$root, " +
            "token=${if (token != null) "[redacted]" else "null"}, encrypt=$encrypt, " +
            "deviceId=$deviceId, memberId=$memberId, " +
            "familyKeyB64=${if (familyKeyB64 != null) "[redacted]" else "null"})"
}

class CloudSettingsStore(context: Context) {

    private val appContext = context.applicationContext
    private val prefs = appContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    private val secure: SharedPreferences by lazy { createSecurePrefs(appContext) }

    private fun createSecurePrefs(context: Context): SharedPreferences {
        val masterKey = MasterKey.Builder(context)
            .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
            .build()
        return EncryptedSharedPreferences.create(
            context,
            SECURE_PREFS,
            masterKey,
            EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
            EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
        )
    }

    fun load(): CloudSettings {
        val deviceId = prefs.getString(KEY_DEVICE_ID, null)
            ?: UUID.randomUUID().toString().also {
                prefs.edit().putString(KEY_DEVICE_ID, it).apply()
            }
        return CloudSettings(
            provider = prefs.getString(KEY_PROVIDER, PROVIDER_LOCAL) ?: PROVIDER_LOCAL,
            url = prefs.getString(KEY_URL, "") ?: "",
            root = prefs.getString(KEY_ROOT, "") ?: "",
            token = secure.getString(KEY_TOKEN, null),
            encrypt = prefs.getBoolean(KEY_ENCRYPT, false),
            deviceId = deviceId,
            memberId = prefs.getString(KEY_MEMBER_ID, DEFAULT_MEMBER_ID) ?: DEFAULT_MEMBER_ID,
            familyKeyB64 = secure.getString(KEY_FAMILY_KEY, null),
        )
    }

    fun save(settings: CloudSettings) {
        prefs.edit()
            .putString(KEY_PROVIDER, settings.provider)
            .putString(KEY_URL, settings.url)
            .putString(KEY_ROOT, settings.root)
            .putBoolean(KEY_ENCRYPT, settings.encrypt)
            .putString(KEY_DEVICE_ID, settings.deviceId)
            .putString(KEY_MEMBER_ID, settings.memberId)
            .apply()

        secure.edit()
            .putString(KEY_TOKEN, settings.token)
            .putString(KEY_FAMILY_KEY, settings.familyKeyB64)
            .apply()
    }

    companion object {
        const val PROVIDER_LOCAL = "local"
        const val PROVIDER_WEBDAV = "webdav"
        const val PROVIDER_YANDEX = "yandex"
        const val DEFAULT_MEMBER_ID = "member-default"

        private const val PREFS = "cloud_settings"
        private const val SECURE_PREFS = "secure_cloud"
        private const val KEY_PROVIDER = "provider"
        private const val KEY_URL = "url"
        private const val KEY_ROOT = "root"
        private const val KEY_ENCRYPT = "encrypt"
        private const val KEY_DEVICE_ID = "device_id"
        private const val KEY_MEMBER_ID = "member_id"
        private const val KEY_TOKEN = "token"
        private const val KEY_FAMILY_KEY = "family_key"
    }
}
