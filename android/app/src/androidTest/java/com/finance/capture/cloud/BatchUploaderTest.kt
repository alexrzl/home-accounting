package com.finance.capture.cloud

import android.content.Context
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.finance.capture.data.CaptureDatabase
import com.finance.capture.data.PendingExpense
import com.finance.capture.data.PendingPhoto
import kotlinx.coroutines.test.runTest
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.security.MessageDigest

/**
 * Instrumented-тесты отправки батча (Спринт 3, WorkManager upload) на LocalFolderClient:
 * структура inbox, manifest последним, sha256, пометка строк uploaded.
 */
@RunWith(AndroidJUnit4::class)
class BatchUploaderTest {

    private lateinit var db: CaptureDatabase
    private lateinit var root: File

    @Before
    fun setUp() {
        val context: Context = ApplicationProvider.getApplicationContext()
        db = Room.inMemoryDatabaseBuilder(context, CaptureDatabase::class.java)
            .allowMainThreadQueries()
            .build()
        root = File(context.cacheDir, "cloud-test-${System.nanoTime()}").apply { mkdirs() }
    }

    @After
    fun tearDown() {
        db.close()
        root.deleteRecursively()
    }

    private fun settings() = CloudSettings(
        provider = CloudSettingsStore.PROVIDER_LOCAL,
        url = "",
        root = "",
        token = null,
        encrypt = false,
        deviceId = "device-test",
        memberId = "member-test",
    )

    private fun uploader() = BatchUploader(
        expenseDao = db.pendingExpenseDao(),
        photoDao = db.pendingPhotoDao(),
        client = LocalFolderClient(root),
        settings = settings(),
        appVersion = "0.1.0",
        noteDao = db.noteDao(),
    )

    @Test
    fun uploadsFilesThenManifestAndMarksRowsUploaded() = runTest {
        val photoFile = File(root, "receipt.jpg").apply { writeBytes(byteArrayOf(1, 2, 3, 4)) }
        db.pendingExpenseDao().insert(
            PendingExpense(
                clientTxId = "tx-1",
                memberId = "member-test",
                deviceId = "device-test",
                amount = 123.45,
                currency = "RUB",
                date = "2026-12-07T20:00:00Z",
                createdAt = "2026-12-07T20:00:00Z",
            )
        )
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

        val result = uploader().uploadPending()

        assertTrue(result is UploadResult.Uploaded)
        val batchId = (result as UploadResult.Uploaded).batchId
        val batchDir = File(root, "home-finance/inbox/device-test/$batchId")
        assertTrue(File(batchDir, "img_001.jpg").exists())
        assertTrue(File(batchDir, "expenses.jsonl").exists())
        val manifestFile = File(batchDir, "manifest.json")
        assertTrue(manifestFile.exists())

        val manifest = JSONObject(manifestFile.readText())
        assertEquals(1, manifest.getInt("schema_version"))
        assertEquals(batchId, manifest.getString("batch_id"))
        assertEquals("device-test", manifest.getString("device_id"))
        assertEquals("member-test", manifest.getString("member_id"))

        val items = manifest.getJSONArray("items")
        assertEquals(2, items.length())
        val photoItem = items.getJSONObject(0)
        assertEquals("photo", photoItem.getString("type"))
        assertEquals("img_001.jpg", photoItem.getString("file"))
        val expectedSha = MessageDigest.getInstance("SHA-256")
            .digest(photoFile.readBytes())
            .joinToString("") { b -> "%02x".format(b.toInt() and 0xFF) }
        assertEquals(expectedSha, photoItem.getString("sha256"))
        assertEquals("expense", items.getJSONObject(1).getString("type"))

        // expenses.jsonl содержит строку расхода
        val jsonl = File(batchDir, "expenses.jsonl").readText()
        assertTrue(jsonl.contains("\"client_tx_id\":\"tx-1\""))

        // строки помечены uploaded
        assertEquals(0, db.pendingExpenseDao().countPending())
        assertEquals(0, db.pendingPhotoDao().countPending())
        assertEquals(1, db.pendingExpenseDao().countAll())
        assertEquals(PendingExpense.STATUS_UPLOADED, db.pendingExpenseDao().all().first().status)
        assertEquals(batchId, db.pendingPhotoDao().all().first().batchId)
    }

    @Test
    fun nothingToUploadWhenQueueEmpty() = runTest {
        val result = uploader().uploadPending()
        assertTrue(result is UploadResult.NothingToUpload)
    }

    @Test
    fun uploadReportsFileProgress() = runTest {
        val photoFile = File(root, "progress.jpg").apply { writeBytes(byteArrayOf(7, 7, 7)) }
        db.pendingExpenseDao().insert(
            PendingExpense(
                clientTxId = "tx-progress",
                memberId = "member-test",
                deviceId = "device-test",
                amount = 10.0,
                currency = "RUB",
                date = "2026-12-13T10:00:00Z",
                createdAt = "2026-12-13T10:00:00Z",
            )
        )
        db.pendingPhotoDao().insert(
            PendingPhoto(
                id = "p-progress",
                filePath = photoFile.absolutePath,
                sha256 = "placeholder",
                sizeBytes = photoFile.length(),
                width = 1,
                height = 1,
                createdAt = "2026-12-13T10:00:00Z",
            )
        )

        val events = mutableListOf<Pair<Int, Int>>()
        uploader().uploadPending { done, total -> events += done to total }

        // photo + expenses.jsonl + manifest.json
        assertEquals(3, events.last().second)
        assertEquals(listOf(0, 1, 2, 3), events.map { it.first })
        assertEquals(setOf(3), events.map { it.second }.toSet())
    }

    @Test
    fun uploadsNotePurchaseAndCorrectionAsNotesJsonl() = runTest {
        val repository = com.finance.capture.data.NoteRepository(db)
        val noteId = repository.createNote("Продукты на неделю")
        repository.addItem(noteId, "Молоко 2,5%")
        repository.addItem(noteId, "Хлеб бородинский")
        val items = db.noteDao().itemsForNote(noteId)
        items.forEach { repository.toggleBought(it.id) }
        val purchaseId = repository.createPurchase(
            noteId = noteId,
            amount = 1250.0,
            groupName = "Продукты",
            tags = listOf("#пятёрочка", "неделя"),
        )
        repository.createCorrection(purchaseId, 1180.0)

        val result = uploader().uploadPending()
        assertTrue(result is UploadResult.Uploaded)
        val batchId = (result as UploadResult.Uploaded).batchId
        val batchDir = File(root, "home-finance/inbox/device-test/$batchId")
        val notesFile = File(batchDir, "notes.jsonl")
        assertTrue(notesFile.exists())
        val lines = notesFile.readText().trim().lines().map { JSONObject(it) }
        assertEquals(2, lines.size)
        val purchase = lines.first { it.getString("type") == "purchase" }
        assertEquals(purchaseId, purchase.getString("doc_id"))
        assertEquals("Продукты на неделю", purchase.getString("note_title"))
        assertEquals(1250.0, purchase.getDouble("amount"), 0.001)
        assertEquals("Продукты", purchase.getString("group"))
        assertEquals("пятёрочка", purchase.getJSONArray("tags").getString(0))
        assertEquals(2, purchase.getJSONArray("items").length())
        val correction = lines.first { it.getString("type") == "correction" }
        assertEquals(purchaseId, correction.getString("parent_id"))
        assertEquals(1180.0, correction.getDouble("amount"), 0.001)
        assertEquals(-70.0, correction.getDouble("delta"), 0.001)

        val manifest = JSONObject(File(batchDir, "manifest.json").readText())
        val types = manifest.getJSONArray("items")
        val kinds = (0 until types.length()).map { types.getJSONObject(it).getString("type") }
        assertTrue(kinds.contains("note"))
        assertTrue(kinds.contains("expense"))
        assertEquals(0, db.noteDao().countPendingSends())
        assertEquals(
            com.finance.capture.data.NoteSendEntity.STATUS_UPLOADED,
            db.noteDao().send(purchaseId)?.uploadStatus,
        )
        assertEquals(batchId, db.noteDao().send(purchaseId)?.batchId)
    }
}
