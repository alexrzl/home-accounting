package com.finance.capture.cloud

import android.content.Context
import android.util.Base64
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.finance.capture.data.CaptureDatabase
import com.finance.capture.data.PendingPhoto
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** Полный E2E-путь: CloudSettingsStore → CloudClientFactory → EncryptedCloudClient → LocalFolderClient. */
@RunWith(AndroidJUnit4::class)
class E2eUploadTest {

    private lateinit var db: CaptureDatabase
    private lateinit var context: Context
    private val keyBytes = ByteArray(32) { 5 }

    @Before
    fun setUp() {
        context = ApplicationProvider.getApplicationContext()
        db = Room.inMemoryDatabaseBuilder(context, CaptureDatabase::class.java)
            .allowMainThreadQueries()
            .build()
    }

    @After
    fun tearDown() {
        db.close()
    }

    @Test
    fun factoryEncryptsBatchWithPairedKey() = runTest {
        val photoFile = File(context.cacheDir, "e2e-${System.nanoTime()}.jpg").apply {
            writeBytes(byteArrayOf(1, 2, 3))
        }
        db.pendingPhotoDao().insert(
            PendingPhoto(
                id = "p1",
                filePath = photoFile.absolutePath,
                sha256 = "placeholder",
                sizeBytes = photoFile.length(),
                width = 1,
                height = 1,
                createdAt = "2026-12-07T20:00:00Z",
            )
        )

        val keyB64 = Base64.encodeToString(keyBytes, Base64.NO_WRAP)
        val settings = CloudSettings(
            provider = CloudSettingsStore.PROVIDER_LOCAL,
            url = "",
            root = "",
            token = null,
            encrypt = true,
            deviceId = "dev-e2e",
            memberId = "member-e2e",
            familyKeyB64 = keyB64,
        )
        val client = CloudClientFactory.create(context, settings)
        val uploader = BatchUploader(
            expenseDao = db.pendingExpenseDao(),
            photoDao = db.pendingPhotoDao(),
            client = client,
            settings = settings,
            appVersion = "0.1.0",
        )

        val result = uploader.uploadPending()

        assertTrue(result is UploadResult.Uploaded)
        val batchId = (result as UploadResult.Uploaded).batchId
        val batchPath = "home-finance/inbox/dev-e2e/$batchId"
        val photoContainer = File(context.filesDir, "cloud-sim/$batchPath/img_001.jpg")
        val manifestContainer = File(context.filesDir, "cloud-sim/$batchPath/manifest.json")

        assertTrue(photoContainer.exists())
        assertTrue(manifestContainer.exists())
        assertTrue(Hfe1.isContainer(photoContainer.readBytes()))
        assertTrue(Hfe1.isContainer(manifestContainer.readBytes()))

        val key = FamilyKey.of(keyBytes)
        val aad = normalizeAad("$batchPath/img_001.jpg").toByteArray()
        assertArrayEquals(
            byteArrayOf(1, 2, 3),
            Hfe1.decrypt(key, aad, photoContainer.readBytes()),
        )

        photoFile.delete()
    }
}
