package com.finance.capture.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** JVM-тест парсинга outbox-статуса (Спринт 7, FR-AND-04), контракт core/src/outbox.rs §7.4. */
class BatchStatusParserTest {

    @Test
    fun parsesValidStatusWithItems() {
        val json = """
            {
              "schema_version": 1,
              "batch_id": "batch-1",
              "status": "needs_review",
              "processed_at": "2026-12-09T10:00:00Z",
              "error": null,
              "items": [
                {"client_tx_id":"tx-1","transaction_id":"txn-1","status":"new_item",
                 "reason":"no_rule","receipt_id":"receipt-1","kind":"receipt"},
                {"client_tx_id":"client-2","transaction_id":"txn-2","status":"committed","kind":"transaction"}
              ]
            }
        """.trimIndent()

        val status = BatchStatusParser.parse(json)

        assertEquals("batch-1", status.batchId)
        assertEquals("needs_review", status.status)
        assertEquals("2026-12-09T10:00:00Z", status.processedAt)
        assertNull(status.error)
        assertEquals(2, status.items.size)
        assertEquals("tx-1", status.items[0].clientTxId)
        assertEquals("new_item", status.items[0].status)
        assertEquals("receipt-1", status.items[0].receiptId)
        assertEquals("transaction", status.items[1].kind)
        assertNull(status.items[1].receiptId)
    }

    @Test
    fun unknownStatusIsPreservedVerbatim() {
        val status = BatchStatusParser.parse(
            """{"schema_version":1,"batch_id":"b","status":"weird_future_status","processed_at":"2026-12-09T10:00:00Z"}"""
        )
        assertEquals("weird_future_status", status.status)
    }

    @Test
    fun emptyItemsListIsEmpty() {
        val status = BatchStatusParser.parse(
            """{"schema_version":1,"batch_id":"b","status":"committed","processed_at":"2026-12-09T10:00:00Z","items":[]}"""
        )
        assertEquals("committed", status.status)
        assertTrue(status.items.isEmpty())
    }

    @Test
    fun missingItemsFieldIsEmpty() {
        val status = BatchStatusParser.parse(
            """{"schema_version":1,"batch_id":"b","status":"committed","processed_at":"2026-12-09T10:00:00Z"}"""
        )
        assertTrue(status.items.isEmpty())
    }

    @Test
    fun nullErrorStaysNull() {
        val status = BatchStatusParser.parse(
            """{"schema_version":1,"batch_id":"b","status":"rejected","processed_at":"2026-12-09T10:00:00Z","error":null}"""
        )
        assertNull(status.error)
    }

    @Test
    fun errorStringIsParsed() {
        val status = BatchStatusParser.parse(
            """{"schema_version":1,"batch_id":"b","status":"rejected","processed_at":"2026-12-09T10:00:00Z","error":"bad receipt"}"""
        )
        assertEquals("bad receipt", status.error)
    }

    @Test
    fun parsesBatchTotalAndCategories() {
        val status = BatchStatusParser.parse(
            """
            {
              "schema_version": 1,
              "batch_id": "b",
              "status": "committed",
              "processed_at": "2026-12-13T10:00:00Z",
              "total": 1250.5,
              "currency": "RUB",
              "categories": [
                {"name": "Продукты", "amount": 1000.5, "color": "#5B3DF5"},
                {"name": "Кафе", "amount": 250.0}
              ],
              "items": []
            }
            """.trimIndent(),
        )
        assertEquals(1250.5, status.total!!, 0.001)
        assertEquals("RUB", status.currency)
        assertEquals(2, status.categories.size)
        assertEquals("Продукты", status.categories[0].name)
        assertEquals("#5B3DF5", status.categories[0].color)
        assertNull(status.categories[1].color)
    }

    @Test
    fun missingTotalStaysNull() {
        val status = BatchStatusParser.parse(
            """{"schema_version":1,"batch_id":"b","status":"pending","processed_at":"2026-12-13T10:00:00Z"}"""
        )
        assertNull(status.total)
        assertNull(status.currency)
        assertTrue(status.categories.isEmpty())
    }
}
