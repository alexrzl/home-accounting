package com.finance.capture.cloud

import com.finance.capture.data.NoteItemEntity
import com.finance.capture.data.NoteSendEntity
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class NoteUploadFormatTest {
    private val purchase = NoteSendEntity(
        id = "purchase-1",
        noteId = "note-1",
        noteTitle = "Продукты на неделю",
        kind = NoteSendEntity.KIND_PURCHASE,
        amount = 1250.0,
        groupName = "Продукты",
        tagsJson = "[\"пятёрочка\",\"неделя\"]",
        date = "2026-12-20",
        createdAt = "2026-12-20T19:42:00Z",
    )
    private val correction = NoteSendEntity(
        id = "correction-1",
        noteId = "note-1",
        noteTitle = "Продукты на неделю",
        kind = NoteSendEntity.KIND_CORRECTION,
        parentId = "purchase-1",
        amount = 1180.0,
        previousAmount = 1250.0,
        delta = -70.0,
        groupName = "Продукты",
        tagsJson = "[\"пятёрочка\"]",
        date = "2026-12-20",
        createdAt = "2026-12-20T20:14:00Z",
    )

    @Test
    fun purchaseLineCarriesItemsGroupAndTags() {
        val items = listOf(
            NoteItemEntity("i1", "note-1", "Молоко", 0, createdAt = "2026-12-20T19:00:00Z"),
            NoteItemEntity("i2", "note-1", "Хлеб", 1, createdAt = "2026-12-20T19:01:00Z"),
        )
        val json = JSONObject(NoteUploadFormat.jsonLine(purchase, items))
        assertEquals("purchase", json.getString("type"))
        assertEquals("purchase-1", json.getString("doc_id"))
        assertEquals("RUB", json.getString("currency"))
        assertEquals("Продукты", json.getString("group"))
        assertEquals(2, json.getJSONArray("items").length())
        assertEquals("Молоко", json.getJSONArray("items").getJSONObject(0).getString("name"))
        assertEquals("неделя", json.getJSONArray("tags").getString(1))
    }

    @Test
    fun correctionLineReferencesParentWithDeltaAndNoItems() {
        val json = JSONObject(NoteUploadFormat.jsonLine(correction, emptyList()))
        assertEquals("correction", json.getString("type"))
        assertEquals("purchase-1", json.getString("parent_id"))
        assertEquals(1180.0, json.getDouble("amount"), 0.001)
        assertEquals(-70.0, json.getDouble("delta"), 0.001)
        assertFalse(json.has("items"))
    }

    @Test
    fun jsonlContainsOneLinePerSend() {
        val jsonl = NoteUploadFormat.jsonl(listOf(purchase, correction), mapOf(purchase.id to emptyList()))
        val lines = jsonl.lines()
        assertEquals(2, lines.size)
        assertTrue(lines[0].contains("\"type\":\"purchase\""))
        assertTrue(lines[1].contains("\"type\":\"correction\""))
    }
}
