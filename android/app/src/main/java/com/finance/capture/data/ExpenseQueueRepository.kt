package com.finance.capture.data

import java.time.Instant
import java.time.LocalDate
import java.util.UUID

/**
 * Обёртка над Room-очередью. Держит offline-состояние до Спринта 3
 * (WorkManager upload / pairing подставят реальные member_id/device_id).
 */
class ExpenseQueueRepository(
    private val dao: PendingExpenseDao,
    private val memberId: String = DEFAULT_MEMBER_ID,
    private val deviceId: String = DEFAULT_DEVICE_ID,
) {

    suspend fun addManualExpense(amount: Double, currency: String = "RUB", comment: String? = null) {
        require(amount > 0.0) { "amount must be positive" }
        val now = Instant.now().toString()
        // date — локальный календарный день пользователя (контракт §7.2);
        // createdAt остаётся точным Instant для аудита/сортировки.
        val today = LocalDate.now().toString()
        dao.insert(
            PendingExpense(
                clientTxId = UUID.randomUUID().toString(),
                memberId = memberId,
                deviceId = deviceId,
                amount = amount,
                currency = currency,
                date = today,
                comment = comment,
                createdAt = now,
            )
        )
    }

    suspend fun pendingCount(): Int = dao.countPending()

    suspend fun totalCount(): Int = dao.countAll()

    suspend fun pendingItems(): List<PendingExpense> = dao.pending()

    companion object {
        // TODO(Спринт 3): member_id/device_id из pairing QR и Android Keystore.
        const val DEFAULT_MEMBER_ID = "member-default"
        const val DEFAULT_DEVICE_ID = "device-local"
    }
}
