package com.finance.capture.cloud

import com.finance.capture.data.NoteItemEntity
import com.finance.capture.data.NoteRules
import com.finance.capture.data.NoteSendEntity
import org.json.JSONArray
import org.json.JSONObject

/**
 * JSONL-контракт файла `notes.jsonl` в батче inbox.
 * Одна строка = один документ: отправка покупки (purchase) или корректировка суммы (correction).
 */
object NoteUploadFormat {
    const val FILE_NAME = "notes.jsonl"
    const val SCHEMA_VERSION = 1

    fun jsonLine(send: NoteSendEntity, items: List<NoteItemEntity>): String {
        require(send.kind == NoteSendEntity.KIND_PURCHASE || send.kind == NoteSendEntity.KIND_CORRECTION) {
            "unknown note send kind: ${send.kind}"
        }
        return JSONObject().apply {
            put("schema_version", SCHEMA_VERSION)
            put("type", send.kind)
            put("doc_id", send.id)
            put("note_id", send.noteId)
            put("note_title", send.noteTitle)
            put("amount", send.amount)
            put("currency", "RUB")
            put("date", send.date)
            put("created_at", send.createdAt)
            if (send.kind == NoteSendEntity.KIND_CORRECTION) {
                send.parentId?.let { put("parent_id", it) }
                send.previousAmount?.let { put("previous_amount", it) }
                send.delta?.let { put("delta", it) }
            }
            send.groupName?.takeIf { it.isNotBlank() }?.let { put("group", it) }
            val tags = NoteRules.tagsFromJson(send.tagsJson)
            if (tags.isNotEmpty()) {
                put("tags", JSONArray().apply { tags.forEach { put(it) } })
            }
            if (send.kind == NoteSendEntity.KIND_PURCHASE) {
                put(
                    "items",
                    JSONArray().apply {
                        items.forEach { item ->
                            put(JSONObject().put("name", item.name))
                        }
                    },
                )
            }
        }.toString()
    }

    fun jsonl(sends: List<NoteSendEntity>, itemsBySend: Map<String, List<NoteItemEntity>>): String =
        sends.joinToString(separator = "\n") { send ->
            jsonLine(send, itemsBySend[send.id].orEmpty())
        }
}
