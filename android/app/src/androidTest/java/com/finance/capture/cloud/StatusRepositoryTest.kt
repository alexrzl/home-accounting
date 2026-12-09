package com.finance.capture.cloud

import android.content.Context
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.finance.capture.data.CaptureDatabase
import com.finance.capture.data.PendingPhoto
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/**
 * Чтение outbox-статусов (Спринт 7, FR-AND-04): GET → парсинг → Room-кэш → экранные карточки.
 * Покрывает и plain (local), и E2E (EncryptedCloudClient) пути.
 */
@RunWith(AndroidJUnit4::class)
class StatusRepositoryTest {

    private lateinit var context: Context
    private lateinit var db: CaptureDatabase
    private lateinit var root: File

    @Before
    fun setUp() {
        context = ApplicationProvider.getApplicationContext()
        db = Room.inMemoryDatabaseBuilder(context, CaptureDatabase::class.java)
            .allowMainThreadQueries()
            .build()
        root = File(context.cacheDir, "status-test-${System.nanoTime()}").apply { mkdirs() }
    }

    @After
    fun tearDown() {
        db.close()
        root.deleteRecursively()
    }

    private fun statusJson(batchId: String, status: String): String =
        """{"schema_version":1,"batch_id":"$batchId","status":"$status","processed_at":"2026-12-09T10:00:00Z","items":[]}"""

    private suspend fun seedPhoto(batchId: String) {
        db.pendingPhotoDao().insert(
            PendingPhoto(
                id = "p-$batchId",
                filePath = "/tmp/p.jpg",
                sha256 = "sha",
                sizeBytes = 1,
                width = 1,
                height = 1,
                createdAt = "2026-12-09T10:00:00Z",
                status = PendingPhoto.STATUS_UPLOADED,
                batchId = batchId,
            )
        )
    }

    @Test
    fun refreshFetchesAndCachesPlainStatus() = runTest {
        val batchId = "batch-1"
        File(root, "home-finance/outbox/status/$batchId.json").apply {
            parentFile?.mkdirs()
            writeText(statusJson(batchId, "recognized"))
        }
        seedPhoto(batchId)

        val repo = StatusRepository(
            db.pendingExpenseDao(), db.pendingPhotoDao(), db.batchStatusDao(),
            LocalFolderClient(root),
        )

        assertEquals(1, repo.refresh().updated)
        assertEquals("recognized", db.batchStatusDao().byId(batchId)?.status)

        val cards = repo.observeBatches().first()
        assertEquals(1, cards.size)
        assertEquals(batchId, cards[0].batchId)
        assertEquals("recognized", cards[0].status)
        assertEquals(1, cards[0].fileCount)
    }

    @Test
    fun encryptedGetDecryptsStatusContainer() = runTest {
        val batchId = "batch-2"
        val key = FamilyKey.of(ByteArray(32) { 7 })
        val path = "home-finance/outbox/status/$batchId.json"
        val plaintext = statusJson(batchId, "committed").toByteArray()
        File(root, path).apply {
            parentFile?.mkdirs()
            writeBytes(Hfe1.encrypt(key, normalizeAad(path).toByteArray(), plaintext))
        }
        seedPhoto(batchId)

        val repo = StatusRepository(
            db.pendingExpenseDao(), db.pendingPhotoDao(), db.batchStatusDao(),
            EncryptedCloudClient(LocalFolderClient(root), key),
        )

        assertEquals(1, repo.refresh().updated)
        assertEquals("committed", db.batchStatusDao().byId(batchId)?.status)
    }

    @Test
    fun refreshSkipsMissingStatusFileWithoutCrash() = runTest {
        seedPhoto("batch-3")

        val repo = StatusRepository(
            db.pendingExpenseDao(), db.pendingPhotoDao(), db.batchStatusDao(),
            LocalFolderClient(root),
        )

        val result = repo.refresh()
        assertEquals(0, result.updated)
        assertEquals(0, result.failed)
        assertEquals(0, db.batchStatusDao().all().size)
    }
}
