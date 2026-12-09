package com.finance.capture.data

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import kotlinx.coroutines.flow.Flow

@Dao
interface PendingExpenseDao {

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insert(expense: PendingExpense)

    @Query("SELECT * FROM pending_expenses ORDER BY createdAt DESC")
    suspend fun all(): List<PendingExpense>

    @Query("SELECT * FROM pending_expenses ORDER BY createdAt DESC")
    fun observeAll(): Flow<List<PendingExpense>>

    @Query("SELECT DISTINCT batchId FROM pending_expenses WHERE batchId IS NOT NULL")
    suspend fun distinctBatchIds(): List<String>

    /** Очередь на отправку: ещё не в батче, в порядке создания. */
    @Query("SELECT * FROM pending_expenses WHERE status = 'pending' ORDER BY createdAt ASC")
    suspend fun pending(): List<PendingExpense>

    @Query("SELECT COUNT(*) FROM pending_expenses WHERE status = 'pending'")
    suspend fun countPending(): Int

    @Query("SELECT COUNT(*) FROM pending_expenses")
    suspend fun countAll(): Int

    @Query("UPDATE pending_expenses SET status = :status, batchId = :batchId WHERE clientTxId IN (:ids)")
    suspend fun markStatus(ids: List<String>, status: String, batchId: String?)

    @Query("UPDATE pending_expenses SET attempts = attempts + 1, status = :status WHERE clientTxId IN (:ids)")
    suspend fun failAttempt(ids: List<String>, status: String)

    @Query("DELETE FROM pending_expenses WHERE status = :status")
    suspend fun deleteByStatus(status: String)

    @Query("UPDATE pending_expenses SET batchId = :batchId WHERE status = 'pending'")
    suspend fun assignPendingBatch(batchId: String)
}
