package com.finance.capture.update

import android.content.Context
import androidx.core.content.FileProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** Instrumented-тест конфигурации FileProvider (authority + path updates/). */
@RunWith(AndroidJUnit4::class)
class UpdateInstallerTest {

    @Test
    fun fileProviderUriIsResolvable() {
        val context: Context = InstrumentationRegistry.getInstrumentation().targetContext
        val authority = "${context.packageName}.files"
        val dir = File(context.cacheDir, "updates")
        dir.mkdirs()
        val file = File(dir, "finance-test.apk")
        file.writeText("dummy-apk")
        // Бросает IllegalArgumentException, если authority/path не настроены в манифесте.
        val uri = FileProvider.getUriForFile(context, authority, file)
        assertTrue(uri.toString().startsWith("content://$authority/"))
        file.delete()
    }
}
