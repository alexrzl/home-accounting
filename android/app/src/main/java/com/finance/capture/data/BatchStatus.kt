package com.finance.capture.data

import androidx.room.Entity
import androidx.room.PrimaryKey
import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant

/**
 * Статус батча из облачного outbox (Спринт 7, FR-AND-04), контракт core/src/outbox.rs §7.4.
 * Парсер сохраняет неизвестные статусы как есть (маппинг в UI, не здесь).
 */

data class BatchStatusItem(
    val clientTxId: String,
    val transactionId: String? = null,
    val status: String,
    val reason: String? = null,
    val receiptId: String? = null,
    val kind: String,
)

data class BatchStatus(
    val batchId: String,
    val status: String,
    val processedAt: String,
    val error: String? = null,
    val items: List<BatchStatusItem> = emptyList(),
) {
    fun toEntity(updatedAt: String = Instant.now().toString()): BatchStatusEntity =
        BatchStatusEntity(
            batchId = batchId,
            status = status,
            processedAt = processedAt,
            error = error,
            updatedAt = updatedAt,
        )
}

/** Room-кэш статуса батча (только batch-уровень; items не хранятся). */
@Entity(tableName = "batch_statuses")
data class BatchStatusEntity(
    @PrimaryKey val batchId: String,
    val status: String,
    val processedAt: String,
    val error: String? = null,
    val updatedAt: String,
)

object BatchStatusParser {

    fun parse(bytes: ByteArray): BatchStatus = parse(String(bytes, Charsets.UTF_8))

    fun parse(json: String): BatchStatus {
        val obj = JSONObject(json)
        val itemsArray = obj.optJSONArray("items") ?: JSONArray()
        val items = buildList {
            for (i in 0 until itemsArray.length()) {
                val item = itemsArray.optJSONObject(i) ?: continue
                add(
                    BatchStatusItem(
                        clientTxId = item.optString("client_tx_id", ""),
                        transactionId = item.nullableString("transaction_id"),
                        status = item.optString("status", ""),
                        reason = item.nullableString("reason"),
                        receiptId = item.nullableString("receipt_id"),
                        kind = item.optString("kind", "receipt"),
                    )
                )
            }
        }
        return BatchStatus(
            batchId = obj.optString("batch_id", ""),
            status = obj.optString("status", ""),
            processedAt = obj.optString("processed_at", ""),
            error = obj.nullableString("error"),
            items = items,
        )
    }

    /** org.json `optString` отдаёт "null" для явного null — читаем явно. */
    private fun JSONObject.nullableString(key: String): String? =
        if (!has(key) || isNull(key)) null else getString(key)
}
