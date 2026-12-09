package com.finance.capture.data

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import kotlinx.coroutines.flow.Flow

@Dao
interface PendingPhotoDao {

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insert(photo: PendingPhoto)

    @Query("SELECT * FROM pending_photos ORDER BY createdAt DESC")
    suspend fun all(): List<PendingPhoto>

    @Query("SELECT * FROM pending_photos ORDER BY createdAt DESC")
    fun observeAll(): Flow<List<PendingPhoto>>

    @Query("SELECT DISTINCT batchId FROM pending_photos WHERE batchId IS NOT NULL")
    suspend fun distinctBatchIds(): List<String>

    @Query("SELECT * FROM pending_photos WHERE status = 'pending' ORDER BY createdAt ASC")
    suspend fun pending(): List<PendingPhoto>

    @Query("SELECT COUNT(*) FROM pending_photos WHERE status = 'pending'")
    suspend fun countPending(): Int

    @Query("SELECT COUNT(*) FROM pending_photos")
    suspend fun countAll(): Int

    @Query("UPDATE pending_photos SET status = :status, batchId = :batchId WHERE id IN (:ids)")
    suspend fun markStatus(ids: List<String>, status: String, batchId: String?)

    @Query("DELETE FROM pending_photos WHERE status = :status")
    suspend fun deleteByStatus(status: String)

    @Query("UPDATE pending_photos SET batchId = :batchId WHERE status = 'pending'")
    suspend fun assignPendingBatch(batchId: String)
}
