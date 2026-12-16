package com.finance.capture.data

import androidx.room.Entity
import androidx.room.PrimaryKey

/**
 * История подсказок для поля «Что за покупка?» в ручном вводе.
 * `normalized` — ключ дедупликации (trim + lowercase), `text` — как показываем пользователю.
 */
@Entity(tableName = "purchase_hints")
data class PurchaseHint(
    @PrimaryKey val normalized: String,
    val text: String,
    val lastUsedAt: Long,
    val useCount: Int,
)

/** Чистые правила подсказок (без Android-зависимостей — покрываются JVM-тестами). */
object PurchaseHintRules {
    const val MAX_LENGTH = 60
    const val RECENT_LIMIT = 4
    const val SUGGEST_LIMIT = 5

    fun sanitize(raw: String): String = raw.trim().take(MAX_LENGTH).trim()

    fun normalize(raw: String): String = raw.trim().lowercase()

    /** Последние значения для чипов «Недавние». */
    fun recent(
        hints: List<PurchaseHint>,
        limit: Int = RECENT_LIMIT,
    ): List<PurchaseHint> = hints
        .sortedWith(
            compareByDescending<PurchaseHint> { it.lastUsedAt }
                .thenByDescending { it.useCount }
                .thenBy { it.text.lowercase() },
        )
        .take(limit)

    /**
     * Подсказки при вводе: фильтр по подстроке без учёта регистра,
     * сначала совпадения с начала слова, затем по свежести/частоте; максимум [limit].
     */
    fun suggest(
        hints: List<PurchaseHint>,
        query: String,
        limit: Int = SUGGEST_LIMIT,
    ): List<PurchaseHint> {
        val needle = normalize(query)
        if (needle.isEmpty()) return emptyList()
        return hints
            .filter { it.text.lowercase().contains(needle) }
            .sortedWith(
                compareBy<PurchaseHint> { if (it.text.lowercase().startsWith(needle)) 0 else 1 }
                    .thenByDescending { it.lastUsedAt }
                    .thenByDescending { it.useCount }
                    .thenBy { it.text.lowercase() },
            )
            .take(limit)
    }
}
