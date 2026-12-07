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
 * Instrumented-тесты DAO офлайн-очереди (Спринт 3): Room in-memory на устройстве/эмуляторе.
 * Запуск: `gradlew :app:connectedDebugAndroidTest`.
 */
@RunWith(AndroidJUnit4::class)
class PendingExpenseDaoTest {

    private lateinit var db: CaptureDatabase
    private lateinit var dao: PendingExpenseDao

    @Before
    fun setUp() {
        val context: Context = ApplicationProvider.getApplicationContext()
        db = Room.inMemoryDatabaseBuilder(context, CaptureDatabase::class.java)
            .allowMainThreadQueries()
            .build()
        dao = db.pendingExpenseDao()
    }

    @After
    fun tearDown() {
        db.close()
    }

    private fun expense(id: String, amount: Double = 123.45) = PendingExpense(
        clientTxId = id,
        memberId = "member-default",
        deviceId = "device-test",
        amount = amount,
        currency = "RUB",
        date = "2026-12-07T20:00:00Z",
        createdAt = "2026-12-07T20:00:00Z",
    )

    @Test
    fun insertAndReadPending() = runTest {
        assertEquals(0, dao.countPending())

        dao.insert(expense("tx-1"))

        assertEquals(1, dao.countPending())
        assertEquals(1, dao.countAll())
        val pending = dao.pending()
        assertEquals(1, pending.size)
        assertEquals(123.45, pending[0].amount, 0.0001)
        assertEquals(PendingExpense.STATUS_PENDING, pending[0].status)
        assertEquals("RUB", pending[0].currency)
    }

    @Test
    fun markStatusMovesOutOfPending() = runTest {
        dao.insert(expense("tx-1"))
        dao.insert(expense("tx-2", amount = 50.0))
        assertEquals(2, dao.countPending())

        dao.markStatus(listOf("tx-1"), PendingExpense.STATUS_UPLOADED, "batch-1")

        assertEquals(1, dao.countPending())
        val uploaded = dao.all().first { it.clientTxId == "tx-1" }
        assertEquals(PendingExpense.STATUS_UPLOADED, uploaded.status)
        assertEquals("batch-1", uploaded.batchId)
    }

    @Test
    fun failAttemptIncrementsAndLeavesPending() = runTest {
        dao.insert(expense("tx-1"))

        dao.failAttempt(listOf("tx-1"), PendingExpense.STATUS_FAILED)

        assertEquals(0, dao.countPending())
        val failed = dao.all().first()
        assertEquals(PendingExpense.STATUS_FAILED, failed.status)
        assertEquals(1, failed.attempts)
    }

    @Test
    fun deleteByStatusRemovesRows() = runTest {
        dao.insert(expense("tx-1"))
        dao.markStatus(listOf("tx-1"), PendingExpense.STATUS_UPLOADED, "b")

        assertEquals(1, dao.countAll())
        dao.deleteByStatus(PendingExpense.STATUS_UPLOADED)
        assertEquals(0, dao.countAll())
    }

    @Test
    fun replaceOnSameClientTxIdKeepsSingleRow() = runTest {
        dao.insert(expense("tx-1", amount = 10.0))
        dao.insert(expense("tx-1", amount = 20.0))

        assertEquals(1, dao.countAll())
        assertEquals(20.0, dao.all().first().amount, 0.0001)
    }
}
