package com.finance.capture.cloud

import android.content.Context
import android.util.Base64
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Keystore-хранилище секретов (token + семейный ключ) через EncryptedSharedPreferences. */
@RunWith(AndroidJUnit4::class)
class CloudSettingsStoreTest {

    @Test
    fun savesAndLoadsSecretsAndNonSecrets() {
        val context: Context = ApplicationProvider.getApplicationContext()
        val store = CloudSettingsStore(context)
        val keyB64 = Base64.encodeToString(ByteArray(32) { 9 }, Base64.NO_WRAP)
        val settings = CloudSettings(
            provider = "webdav",
            url = "https://disk.example/webdav",
            root = "finance",
            token = "user:pass",
            encrypt = true,
            deviceId = "device-x",
            memberId = "member-x",
            familyKeyB64 = keyB64,
        )

        store.save(settings)
        val loaded = store.load()

        assertEquals("webdav", loaded.provider)
        assertEquals("https://disk.example/webdav", loaded.url)
        assertEquals("finance", loaded.root)
        assertEquals("user:pass", loaded.token)
        assertTrue(loaded.encrypt)
        assertEquals("device-x", loaded.deviceId)
        assertEquals("member-x", loaded.memberId)
        assertEquals(keyB64, loaded.familyKeyB64)
    }
}
