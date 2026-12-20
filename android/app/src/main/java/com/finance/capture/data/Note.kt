package com.finance.capture.data

import androidx.room.Dao
import androidx.room.Entity
import androidx.room.ForeignKey
import androidx.room.Index
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.PrimaryKey
import androidx.room.Query
import kotlinx.coroutines.flow.Flow

/** Заметка-список покупок. Пункты и отправки принадлежат заметке. */
@Entity(tableName = "notes")
data class NoteEntity(
    @PrimaryKey val id: String,
    val title: String,
    val createdAt: String,
    val updatedAt: String,
)

@Entity(
    tableName = "note_items",
    foreignKeys = [
        ForeignKey(
            entity = NoteEntity::class,
            parentColumns = ["id"],
            childColumns = ["noteId"],
            onDelete = ForeignKey.CASCADE,
        ),
    ],
    indices = [Index(value = ["noteId"], name = "index_note_items_noteId")],
)
data class NoteItemEntity(
    @PrimaryKey val id: String,
    val noteId: String,
    val name: String,
    val position: Int,
    val status: String = STATUS_OPEN,
    val sendId: String? = null,
    val createdAt: String,
) {
    companion object {
        const val STATUS_OPEN = "open"
        const val STATUS_BOUGHT = "bought"
        const val STATUS_SENT = "sent"
    }
}

/**
 * Отправка из заметки либо корректировка суммы.
 *
 * purchase: amount — исходная сумма, previousAmount/delta = null.
 * correction: parentId — исходная purchase-отправка; amount — новая сумма,
 * previousAmount — действовавшая сумма до корректировки, delta — разница.
 */
@Entity(
    tableName = "note_sends",
    foreignKeys = [
        ForeignKey(
            entity = NoteEntity::class,
            parentColumns = ["id"],
            childColumns = ["noteId"],
            onDelete = ForeignKey.CASCADE,
        ),
    ],
    indices = [
        Index(value = ["noteId"], name = "index_note_sends_noteId"),
        Index(value = ["parentId"], name = "index_note_sends_parentId"),
    ],
)
data class NoteSendEntity(
    @PrimaryKey val id: String,
    val noteId: String,
    val noteTitle: String,
    val kind: String,
    val parentId: String? = null,
    val amount: Double,
    val previousAmount: Double? = null,
    val delta: Double? = null,
    val groupName: String? = null,
    val tagsJson: String = "[]",
    val date: String,
    val createdAt: String,
    val uploadStatus: String = STATUS_PENDING,
    val batchId: String? = null,
) {
    companion object {
        const val KIND_PURCHASE = "purchase"
        const val KIND_CORRECTION = "correction"
        const val STATUS_PENDING = "pending"
        const val STATUS_UPLOADED = "uploaded"
        const val STATUS_FAILED = "failed"
    }
}

@Dao
interface NoteDao {
    @Query("SELECT * FROM notes ORDER BY updatedAt DESC, createdAt DESC, id DESC")
    fun observeNotes(): Flow<List<NoteEntity>>

    @Query("SELECT * FROM note_items ORDER BY noteId, position, createdAt, id")
    fun observeAllItems(): Flow<List<NoteItemEntity>>

    @Query("SELECT * FROM note_sends ORDER BY createdAt, id")
    fun observeAllSends(): Flow<List<NoteSendEntity>>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insertNote(note: NoteEntity)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insertItem(item: NoteItemEntity)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insertSend(send: NoteSendEntity)

    @Query("SELECT * FROM notes WHERE id = :id")
    suspend fun note(id: String): NoteEntity?

    @Query("SELECT * FROM note_items WHERE noteId = :noteId ORDER BY position, createdAt, id")
    suspend fun itemsForNote(noteId: String): List<NoteItemEntity>

    @Query("SELECT * FROM note_items WHERE id = :id")
    suspend fun item(id: String): NoteItemEntity?

    @Query("SELECT * FROM note_items WHERE noteId = :noteId AND status = 'bought' ORDER BY position, createdAt, id")
    suspend fun boughtItems(noteId: String): List<NoteItemEntity>

    @Query("SELECT COALESCE(MAX(position), -1) FROM note_items WHERE noteId = :noteId")
    suspend fun maxItemPosition(noteId: String): Int

    @Query("SELECT * FROM note_sends WHERE id = :id")
    suspend fun send(id: String): NoteSendEntity?

    @Query("SELECT * FROM note_sends WHERE noteId = :noteId ORDER BY createdAt, id")
    suspend fun sendsForNote(noteId: String): List<NoteSendEntity>

    @Query("SELECT * FROM note_items WHERE sendId = :sendId ORDER BY position, createdAt, id")
    suspend fun itemsForSend(sendId: String): List<NoteItemEntity>

    @Query(
        "SELECT * FROM note_sends WHERE uploadStatus = 'pending' " +
            "ORDER BY CASE WHEN kind = 'purchase' THEN 0 ELSE 1 END, createdAt, id",
    )
    suspend fun pendingSends(): List<NoteSendEntity>

    @Query("SELECT COUNT(*) FROM note_sends WHERE uploadStatus = 'pending'")
    suspend fun countPendingSends(): Int

    @Query("UPDATE notes SET title = :title, updatedAt = :updatedAt WHERE id = :id")
    suspend fun updateNoteTitle(id: String, title: String, updatedAt: String)

    @Query("UPDATE notes SET updatedAt = :updatedAt WHERE id = :id")
    suspend fun touchNote(id: String, updatedAt: String)

    @Query("UPDATE note_items SET status = :status, sendId = :sendId WHERE id = :id")
    suspend fun updateItemState(id: String, status: String, sendId: String?)

    @Query("UPDATE note_items SET name = :name WHERE id = :id")
    suspend fun renameItem(id: String, name: String)

    @Query("DELETE FROM note_items WHERE id = :id")
    suspend fun deleteItem(id: String)

    @Query("UPDATE note_items SET status = 'sent', sendId = :sendId WHERE noteId = :noteId AND status = 'bought'")
    suspend fun markBoughtItemsSent(noteId: String, sendId: String): Int

    @Query("UPDATE note_sends SET batchId = :batchId WHERE id IN (:ids)")
    suspend fun assignSendBatch(ids: List<String>, batchId: String)

    @Query("UPDATE note_sends SET uploadStatus = :status, batchId = :batchId WHERE id IN (:ids)")
    suspend fun markSendStatus(ids: List<String>, status: String, batchId: String?)
}
