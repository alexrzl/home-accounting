package com.finance.capture.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Парсинг outbox-статуса (Спринт 7, FR-AND-04): контракт core/src/outbox.rs §7.4.
 * Неизвестные статусы сохраняются как есть; отсутствующие/пустые items → пустой список.
 */
class BatchStatusParseTest {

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
        assertEquals("txn-1", status.items[0].transactionId)
        assertEquals("new_item", status.items[0].status)
        assertEquals("no_rule", status.items[0].reason)
        assertEquals("receipt-1", status.items[0].receiptId)
        assertEquals("receipt", status.items[0].kind)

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
}
