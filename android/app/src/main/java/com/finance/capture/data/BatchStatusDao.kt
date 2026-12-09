package com.finance.capture.data

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import kotlinx.coroutines.flow.Flow

@Dao
interface BatchStatusDao {

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(status: BatchStatusEntity)

    @Query("SELECT * FROM batch_statuses ORDER BY processedAt DESC")
    suspend fun all(): List<BatchStatusEntity>

    @Query("SELECT * FROM batch_statuses ORDER BY processedAt DESC")
    fun observeAll(): Flow<List<BatchStatusEntity>>

    @Query("SELECT * FROM batch_statuses WHERE batchId = :batchId")
    suspend fun byId(batchId: String): BatchStatusEntity?
}
