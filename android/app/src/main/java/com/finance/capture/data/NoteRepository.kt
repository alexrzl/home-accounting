package com.finance.capture.data

import androidx.room.withTransaction
import java.time.Instant
import java.time.LocalDate
import java.util.UUID

/** Операции с заметками. Все изменения, затрагивающие несколько строк, — в транзакции. */
class NoteRepository(private val db: CaptureDatabase) {
    private val dao = db.noteDao()

    fun observeNotes() = dao.observeNotes()

    fun observeItems() = dao.observeAllItems()

    fun observeSends() = dao.observeAllSends()

    suspend fun pendingUploadCount(): Int = dao.countPendingSends()

    suspend fun pendingSends(): List<NoteSendEntity> = dao.pendingSends()

    suspend fun send(sendId: String): NoteSendEntity? = dao.send(sendId)

    suspend fun itemsForSend(sendId: String): List<NoteItemEntity> = dao.itemsForSend(sendId)

    suspend fun createNote(title: String? = null): String {
        val now = Instant.now().toString()
        val id = UUID.randomUUID().toString()
        dao.insertNote(
            NoteEntity(
                id = id,
                title = title?.trim()?.take(100)?.ifEmpty { null } ?: DEFAULT_TITLE,
                createdAt = now,
                updatedAt = now,
            ),
        )
        return id
    }

    suspend fun renameNote(noteId: String, title: String) {
        val clean = title.trim().take(100).ifEmpty { DEFAULT_TITLE }
        dao.updateNoteTitle(noteId, clean, Instant.now().toString())
    }

    suspend fun addItem(noteId: String, name: String): Boolean {
        val clean = name.trim().take(120)
        if (clean.isEmpty()) return false
        db.withTransaction {
            val now = Instant.now().toString()
            dao.insertItem(
                NoteItemEntity(
                    id = UUID.randomUUID().toString(),
                    noteId = noteId,
                    name = clean,
                    position = dao.maxItemPosition(noteId) + 1,
                    createdAt = now,
                ),
            )
            dao.touchNote(noteId, now)
        }
        return true
    }

    suspend fun renameItem(itemId: String, name: String): Boolean {
        val clean = name.trim().take(120)
        if (clean.isEmpty()) return false
        val item = dao.item(itemId) ?: return false
        if (item.status == NoteItemEntity.STATUS_SENT) return false
        db.withTransaction {
            dao.renameItem(itemId, clean)
            dao.touchNote(item.noteId, Instant.now().toString())
        }
        return true
    }

    suspend fun deleteItem(itemId: String): Boolean {
        val item = dao.item(itemId) ?: return false
        if (item.status == NoteItemEntity.STATUS_SENT) return false
        db.withTransaction {
            dao.deleteItem(itemId)
            dao.touchNote(item.noteId, Instant.now().toString())
        }
        return true
    }

    /**
     * Отмеченный пункт: open ⇄ bought. Отправленные пункты не переключаются
     * (повторно пометить или снять отправленное нельзя).
     */
    suspend fun toggleBought(itemId: String): Boolean {
        val item = dao.item(itemId) ?: return false
        if (item.status == NoteItemEntity.STATUS_SENT) return false
        val next = if (item.status == NoteItemEntity.STATUS_BOUGHT) {
            NoteItemEntity.STATUS_OPEN
        } else {
            NoteItemEntity.STATUS_BOUGHT
        }
        db.withTransaction {
            dao.updateItemState(item.id, next, null)
            dao.touchNote(item.noteId, Instant.now().toString())
        }
        return true
    }

    /**
     * Создаёт отправку из ВСЕХ отмеченных (bought) пунктов заметки.
     * Возвращает id документа-покупки.
     */
    suspend fun createPurchase(
        noteId: String,
        amount: Double,
        groupName: String?,
        tags: List<String>,
    ): String {
        require(amount.isFinite() && amount > 0.0) { "Сумма покупки должна быть больше нуля" }
        val rounded = NoteRules.roundMoney(amount)
        require(rounded > 0.0) { "Сумма покупки слишком мала" }
        val cleanGroup = NoteRules.normalizeGroup(groupName)
        val cleanTags = NoteRules.normalizeTags(tags)
        return db.withTransaction {
            val note = dao.note(noteId) ?: error("Заметка не найдена")
            val bought = dao.boughtItems(noteId)
            require(bought.isNotEmpty()) { "В заметке нет отмеченных пунктов" }
            val now = Instant.now().toString()
            val id = UUID.randomUUID().toString()
            dao.insertSend(
                NoteSendEntity(
                    id = id,
                    noteId = noteId,
                    noteTitle = note.title,
                    kind = NoteSendEntity.KIND_PURCHASE,
                    amount = rounded,
                    groupName = cleanGroup,
                    tagsJson = NoteRules.tagsToJson(cleanTags),
                    date = LocalDate.now().toString(),
                    createdAt = now,
                    uploadStatus = NoteSendEntity.STATUS_PENDING,
                ),
            )
            val count = dao.markBoughtItemsSent(noteId, id)
            check(count == bought.size) { "Не удалось зафиксировать отмеченные пункты" }
            dao.touchNote(noteId, now)
            id
        }
    }

    /**
     * Корректировка суммы к отправке purchase. Состав/отметки/группа/теги
     * не меняются; создаётся отдельный документ correction со ссылкой на исходный.
     */
    suspend fun createCorrection(purchaseId: String, newAmount: Double): String {
        require(newAmount.isFinite() && newAmount >= 0.0) {
            "Новая сумма не может быть отрицательной"
        }
        val rounded = NoteRules.roundMoney(newAmount)
        return db.withTransaction {
            val parent = dao.send(purchaseId)
                ?.takeIf { it.kind == NoteSendEntity.KIND_PURCHASE }
                ?: error("Исходная отправка не найдена")
            val sends = dao.sendsForNote(parent.noteId)
            val previous = NoteRules.currentAmount(parent, sends)
            require(NoteRules.roundMoney(rounded - previous) != 0.0) { "Сумма не изменилась" }
            val now = Instant.now().toString()
            val id = UUID.randomUUID().toString()
            dao.insertSend(
                NoteSendEntity(
                    id = id,
                    noteId = parent.noteId,
                    noteTitle = parent.noteTitle,
                    kind = NoteSendEntity.KIND_CORRECTION,
                    parentId = purchaseId,
                    amount = rounded,
                    previousAmount = previous,
                    delta = NoteRules.roundMoney(rounded - previous),
                    groupName = parent.groupName,
                    tagsJson = parent.tagsJson,
                    date = LocalDate.now().toString(),
                    createdAt = now,
                    uploadStatus = NoteSendEntity.STATUS_PENDING,
                ),
            )
            dao.touchNote(parent.noteId, now)
            id
        }
    }

    companion object {
        const val DEFAULT_TITLE = "Новая заметка"
    }
}
