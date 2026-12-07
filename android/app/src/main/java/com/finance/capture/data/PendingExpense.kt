package com.finance.capture.data

import androidx.room.Entity
import androidx.room.PrimaryKey

/**
 * Офлайн-очередь ручных позиций захвата (Спринт 3).
 *
 * Поля соответствуют контракту `expenses.jsonl` (AI_SPEC §7.2);
 * `status`/`batchId`/`attempts` — локальное состояние доставки, в JSONL не уходят.
 */
@Entity(tableName = "pending_expenses")
data class PendingExpense(
    @PrimaryKey val clientTxId: String,
    val memberId: String,
    val deviceId: String,
    val type: String = TYPE_EXPENSE,
    val amount: Double,
    val currency: String,
    val date: String,
    val categoryHint: String? = null,
    val payeeHint: String? = null,
    val comment: String? = null,
    val createdAt: String,
    val status: String = STATUS_PENDING,
    val batchId: String? = null,
    val attempts: Int = 0,
) {
    companion object {
        const val TYPE_EXPENSE = "expense"
        const val STATUS_PENDING = "pending"
        const val STATUS_UPLOADED = "uploaded"
        const val STATUS_FAILED = "failed"
    }
}
