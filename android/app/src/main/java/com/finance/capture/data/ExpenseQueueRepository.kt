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
    private val purchaseHintDao: PurchaseHintDao,
    private val memberId: String = DEFAULT_MEMBER_ID,
    private val deviceId: String = DEFAULT_DEVICE_ID,
) {

    /**
     * Ручная позиция. [purchaseHint] («Что за покупка?») пишется в оба поля контракта:
     * `category_hint` (ПК сопоставит с существующей категорией по имени) и
     * `comment` (чтобы пояснение сохранилось, даже если категории нет).
     */
    suspend fun addManualExpense(
        amount: Double,
        currency: String = "RUB",
        purchaseHint: String? = null,
        comment: String? = null,
    ) {
        require(amount > 0.0) { "amount must be positive" }
        val now = Instant.now().toString()
        val hint = purchaseHint
            ?.let { PurchaseHintRules.sanitize(it) }
            ?.takeIf { it.isNotEmpty() }
        val savedComment = comment ?: hint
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
                categoryHint = hint,
                comment = savedComment,
                createdAt = now,
            )
        )
        if (hint != null) {
            val normalized = PurchaseHintRules.normalize(hint)
            val existing = purchaseHintDao.find(normalized)
            purchaseHintDao.upsert(
                PurchaseHint(
                    normalized = normalized,
                    text = hint,
                    lastUsedAt = System.currentTimeMillis(),
                    useCount = (existing?.useCount ?: 0) + 1,
                )
            )
        }
    }

    suspend fun pendingCount(): Int = dao.countPending()

    suspend fun totalCount(): Int = dao.countAll()

    suspend fun pendingItems(): List<PendingExpense> = dao.pending()

    suspend fun purchaseHints(): List<PurchaseHint> = purchaseHintDao.all()

    companion object {
        // TODO(Спринт 3): member_id/device_id из pairing QR и Android Keystore.
        const val DEFAULT_MEMBER_ID = "member-default"
        const val DEFAULT_DEVICE_ID = "device-local"
    }
}
