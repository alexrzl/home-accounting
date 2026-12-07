package com.finance.capture.cloud

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** E2E-обёртка на LocalFolderClient: на диске только контейнер HFE1 (DoD Спринта 2/3). */
@RunWith(AndroidJUnit4::class)
class EncryptedCloudClientTest {

    @Test
    fun putWritesHfe1ContainerAndDecryptsWithSameAad() = runTest {
        val context: Context = ApplicationProvider.getApplicationContext()
        val root = File(context.cacheDir, "enc-test-${System.nanoTime()}").apply { mkdirs() }
        val key = FamilyKey.of(ByteArray(32) { 3 })
        val client = EncryptedCloudClient(LocalFolderClient(root), key)
        val path = "home-finance/inbox/dev/batch/img_001.jpg"
        val plaintext = "receipt bytes".toByteArray()

        client.put(path, plaintext)

        val raw = File(root, path).readBytes()
        assertTrue(Hfe1.isContainer(raw))
        assertArrayEquals(plaintext, Hfe1.decrypt(key, normalizeAad(path).toByteArray(), raw))

        root.deleteRecursively()
    }

    @Test
    fun aadNormalizationCollapsesSlashes() {
        assertTrue(normalizeAad("/home-finance//inbox/b/") == "home-finance/inbox/b")
        assertTrue(normalizeAad("a/b.txt") == normalizeAad("/a//b.txt/"))
    }
}
