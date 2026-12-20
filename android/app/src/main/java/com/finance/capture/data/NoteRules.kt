package com.finance.capture.data

import org.json.JSONArray
import kotlin.math.round

/** Чистые правила заметок: используются UI, отправкой и JVM-тестами. */
object NoteRules {
    val defaultGroups = listOf("Продукты", "Для дома", "Аптека", "Подарки")
    val defaultTags = listOf("пятёрочка", "неделя", "акция", "семья", "на дачу")

    fun roundMoney(value: Double): Double = round(value * 100.0) / 100.0

    /** Ввод суммы в поле: пробелы/запятая допустимы; отрицательные и NaN — нет. */
    fun parseAmount(input: String): Double? {
        val normalized = input
            .trim()
            .replace('\u00A0', ' ')
            .replace(" ", "")
            .replace(',', '.')
            .removeSuffix("₽")
        val value = normalized.toDoubleOrNull() ?: return null
        if (!value.isFinite() || value < 0.0) return null
        return roundMoney(value)
    }

    /** Группа: обрезка пробелов, пустая строка — «без группы». */
    fun normalizeGroup(raw: String?): String? =
        raw?.trim()?.take(80)?.takeIf { it.isNotEmpty() }

    /** Тег храним без ведущего «#», в нижнем регистре для поиска дублей. */
    fun normalizeTags(raw: Iterable<String>): List<String> {
        val result = LinkedHashMap<String, String>()
        for (item in raw) {
            val clean = item.trim().trimStart('#').take(60)
            if (clean.isEmpty()) continue
            val key = clean.lowercase()
            if (key !in result) result[key] = clean
            if (result.size >= 30) break
        }
        return result.values.toList()
    }

    fun tagsToJson(tags: List<String>): String = JSONArray(tags).toString()

    fun tagsFromJson(json: String?): List<String> {
        if (json.isNullOrBlank()) return emptyList()
        return runCatching {
            val array = JSONArray(json)
            buildList {
                for (index in 0 until array.length()) {
                    val value = array.optString(index).trim()
                    if (value.isNotEmpty()) add(value)
                }
            }
        }.getOrDefault(emptyList())
    }

    fun correctionsFor(purchaseId: String, sends: List<NoteSendEntity>): List<NoteSendEntity> =
        sends
            .filter { it.kind == NoteSendEntity.KIND_CORRECTION && it.parentId == purchaseId }
            .sortedWith(compareBy<NoteSendEntity> { it.createdAt }.thenBy { it.id })

    /** Действующая сумма покупки после всех корректировок. */
    fun currentAmount(purchase: NoteSendEntity, sends: List<NoteSendEntity>): Double =
        correctionsFor(purchase.id, sends).lastOrNull()?.amount ?: purchase.amount

    /** Сумма до следующей корректировки (для подсчёта разницы в диалоге). */
    fun amountBeforeCorrection(purchase: NoteSendEntity, sends: List<NoteSendEntity>): Double =
        currentAmount(purchase, sends)
}
