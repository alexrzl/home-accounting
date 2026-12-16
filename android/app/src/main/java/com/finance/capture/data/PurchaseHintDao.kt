package com.finance.capture.data

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query

@Dao
interface PurchaseHintDao {

    @Query("SELECT * FROM purchase_hints ORDER BY lastUsedAt DESC")
    suspend fun all(): List<PurchaseHint>

    @Query("SELECT * FROM purchase_hints WHERE normalized = :normalized LIMIT 1")
    suspend fun find(normalized: String): PurchaseHint?

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(hint: PurchaseHint)

    @Query("DELETE FROM purchase_hints")
    suspend fun clear()
}
