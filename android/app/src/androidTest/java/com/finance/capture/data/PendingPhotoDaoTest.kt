package com.finance.capture.data

import android.content.Context
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Instrumented-тесты DAO фото чеков (Спринт 3, CameraX): Room in-memory на устройстве/эмуляторе.
 * Запуск: `gradlew :app:connectedDebugAndroidTest`.
 */
@RunWith(AndroidJUnit4::class)
class PendingPhotoDaoTest {

    private lateinit var db: CaptureDatabase
    private lateinit var dao: PendingPhotoDao

    @Before
    fun setUp() {
        val context: Context = ApplicationProvider.getApplicationContext()
        db = Room.inMemoryDatabaseBuilder(context, CaptureDatabase::class.java)
            .allowMainThreadQueries()
            .build()
        dao = db.pendingPhotoDao()
    }

    @After
    fun tearDown() {
        db.close()
    }

    private fun photo(id: String) = PendingPhoto(
        id = id,
        filePath = "/tmp/$id.jpg",
        sha256 = "abc123",
        sizeBytes = 1000,
        width = 800,
        height = 600,
        createdAt = "2026-12-07T20:00:00Z",
    )

    @Test
    fun insertAndCount() = runTest {
        assertEquals(0, dao.countPending())

        dao.insert(photo("p1"))

        assertEquals(1, dao.countPending())
        assertEquals(1, dao.countAll())
        assertEquals(PendingPhoto.STATUS_PENDING, dao.all().first().status)
    }

    @Test
    fun markStatusMovesOutOfPending() = runTest {
        dao.insert(photo("p1"))
        dao.insert(photo("p2"))
        assertEquals(2, dao.countPending())

        dao.markStatus(listOf("p1"), PendingPhoto.STATUS_UPLOADED, "batch-1")

        assertEquals(1, dao.countPending())
        val uploaded = dao.all().first { it.id == "p1" }
        assertEquals(PendingPhoto.STATUS_UPLOADED, uploaded.status)
        assertEquals("batch-1", uploaded.batchId)
    }

    @Test
    fun deleteByStatusRemovesRows() = runTest {
        dao.insert(photo("p1"))
        dao.markStatus(listOf("p1"), PendingPhoto.STATUS_UPLOADED, "b")

        assertEquals(1, dao.countAll())
        dao.deleteByStatus(PendingPhoto.STATUS_UPLOADED)
        assertEquals(0, dao.countAll())
    }
}
