package com.finance.capture.cloud

import android.content.Context
import java.util.UUID

/**
 * Настройки облака (Спринт 3). Позже заполняются pairing QR (provider/url/root/token/encrypt);
 * device_id создаётся один раз на устройство, member_id — до появления pairing.
 */
data class CloudSettings(
    val provider: String,
    val url: String,
    val root: String,
    val token: String?,
    val encrypt: Boolean,
    val deviceId: String,
    val memberId: String,
)

class CloudSettingsStore(context: Context) {

    private val prefs = context.applicationContext
        .getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    fun load(): CloudSettings {
        val deviceId = prefs.getString(KEY_DEVICE_ID, null)
            ?: UUID.randomUUID().toString().also {
                prefs.edit().putString(KEY_DEVICE_ID, it).apply()
            }
        return CloudSettings(
            provider = prefs.getString(KEY_PROVIDER, PROVIDER_LOCAL) ?: PROVIDER_LOCAL,
            url = prefs.getString(KEY_URL, "") ?: "",
            root = prefs.getString(KEY_ROOT, "") ?: "",
            token = prefs.getString(KEY_TOKEN, null),
            encrypt = prefs.getBoolean(KEY_ENCRYPT, false),
            deviceId = deviceId,
            memberId = prefs.getString(KEY_MEMBER_ID, DEFAULT_MEMBER_ID) ?: DEFAULT_MEMBER_ID,
        )
    }

    fun save(settings: CloudSettings) {
        prefs.edit()
            .putString(KEY_PROVIDER, settings.provider)
            .putString(KEY_URL, settings.url)
            .putString(KEY_ROOT, settings.root)
            .putString(KEY_TOKEN, settings.token)
            .putBoolean(KEY_ENCRYPT, settings.encrypt)
            .putString(KEY_DEVICE_ID, settings.deviceId)
            .putString(KEY_MEMBER_ID, settings.memberId)
            .apply()
    }

    companion object {
        const val PROVIDER_LOCAL = "local"
        const val PROVIDER_WEBDAV = "webdav"
        const val DEFAULT_MEMBER_ID = "member-default"

        private const val PREFS = "cloud_settings"
        private const val KEY_PROVIDER = "provider"
        private const val KEY_URL = "url"
        private const val KEY_ROOT = "root"
        private const val KEY_TOKEN = "token"
        private const val KEY_ENCRYPT = "encrypt"
        private const val KEY_DEVICE_ID = "device_id"
        private const val KEY_MEMBER_ID = "member_id"
    }
}
