package com.finance.capture.data

import android.content.Context
import androidx.room.Room
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** DAO-кэша outbox-статусов (Спринт 7, FR-AND-04): upsert/read/observe. */
@RunWith(AndroidJUnit4::class)
class BatchStatusDaoTest {

    private lateinit var db: CaptureDatabase
    private lateinit var dao: BatchStatusDao

    @Before
    fun setUp() {
        val context: Context = ApplicationProvider.getApplicationContext()
        db = Room.inMemoryDatabaseBuilder(context, CaptureDatabase::class.java)
            .allowMainThreadQueries()
            .build()
        dao = db.batchStatusDao()
    }

    @After
    fun tearDown() {
        db.close()
    }

    private fun entity(
        id: String,
        status: String = "committed",
        processedAt: String = "2026-12-09T10:00:00Z",
        error: String? = null,
    ) = BatchStatusEntity(
        batchId = id,
        status = status,
        processedAt = processedAt,
        error = error,
        updatedAt = "2026-12-09T10:01:00Z",
    )

    @Test
    fun upsertAndReadOrderedByProcessedAt() = runTest {
        dao.upsert(entity("b1", processedAt = "2026-12-09T10:00:00Z"))
        dao.upsert(entity("b2", status = "needs_review", processedAt = "2026-12-09T09:00:00Z", error = "no_rule"))

        val all = dao.all()
        assertEquals(2, all.size)
        assertEquals("b1", all[0].batchId)
        assertEquals("committed", all[0].status)
        assertNull(all[0].error)
        assertEquals("b2", all[1].batchId)
        assertEquals("needs_review", all[1].status)
        assertEquals("no_rule", all[1].error)
    }

    @Test
    fun upsertReplacesSameBatchId() = runTest {
        dao.upsert(entity("b1", status = "committed"))
        dao.upsert(entity("b1", status = "rejected", error = "bad"))

        val all = dao.all()
        assertEquals(1, all.size)
        assertEquals("rejected", all[0].status)
        assertEquals("bad", all[0].error)
    }

    @Test
    fun byIdReturnsNullForUnknown() = runTest {
        dao.upsert(entity("b1"))
        assertNull(dao.byId("missing"))
        assertEquals("b1", dao.byId("b1")?.batchId)
    }
}
