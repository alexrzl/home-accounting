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
    val total: Double? = null,
    val currency: String? = null,
    val categories: List<CategoryExpense> = emptyList(),
    val items: List<BatchStatusItem> = emptyList(),
) {
    fun toEntity(updatedAt: String = Instant.now().toString()): BatchStatusEntity =
        BatchStatusEntity(
            batchId = batchId,
            status = status,
            processedAt = processedAt,
            error = error,
            total = total,
            currency = currency,
            categoriesJson = BatchStatusParser.categoriesJson(categories),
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
    val total: Double? = null,
    val currency: String? = null,
    val categoriesJson: String? = null,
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
            total = if (obj.has("total") && !obj.isNull("total")) {
                obj.optDouble("total")
            } else {
                null
            },
            currency = obj.nullableString("currency"),
            categories = parseCategories(obj.optJSONArray("categories")),
            items = items,
        )
    }

    internal fun parseCategories(json: String?): List<CategoryExpense> {
        if (json.isNullOrBlank()) return emptyList()
        return runCatching {
            parseCategories(JSONArray(json))
        }.getOrDefault(emptyList())
    }

    internal fun parseCategories(array: JSONArray?): List<CategoryExpense> {
        if (array == null) return emptyList()
        return buildList {
            for (i in 0 until array.length()) {
                val item = array.optJSONObject(i) ?: continue
                add(
                    CategoryExpense(
                        name = item.optString("name", "Без категории"),
                        amount = item.optDouble("amount", 0.0),
                        color = item.nullableString("color"),
                    ),
                )
            }
        }
    }

    internal fun categoriesJson(categories: List<CategoryExpense>): String? {
        if (categories.isEmpty()) return null
        return JSONArray().apply {
            categories.forEach { category ->
                put(
                    JSONObject().apply {
                        put("name", category.name)
                        put("amount", category.amount)
                        category.color?.let { put("color", it) }
                    },
                )
            }
        }.toString()
    }

    /** org.json `optString` отдаёт "null" для явного null — читаем явно. */
    private fun JSONObject.nullableString(key: String): String? =
        if (!has(key) || isNull(key)) null else getString(key)
}
