package com.finance.capture.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Подсказки «Что за покупка?»: очистка, недавние и фильтрация при вводе. */
class PurchaseHintRulesTest {

    private fun hint(text: String, lastUsedAt: Long, useCount: Int = 1) =
        PurchaseHint(
            normalized = text.trim().lowercase(),
            text = text,
            lastUsedAt = lastUsedAt,
            useCount = useCount,
        )

    @Test
    fun sanitizeTrimsAndCapsLength() {
        assertEquals("Продукты", PurchaseHintRules.sanitize("  Продукты  "))
        assertEquals(PurchaseHintRules.MAX_LENGTH, PurchaseHintRules.sanitize("x".repeat(100)).length)
        assertEquals("", PurchaseHintRules.sanitize("   "))
        assertEquals("продукты", PurchaseHintRules.normalize(" Продукты "))
    }

    @Test
    fun recentSortedByLastUsedAndLimited() {
        val hints = listOf(
            hint("А", 10),
            hint("Б", 40),
            hint("В", 30),
            hint("Г", 20),
            hint("Д", 50),
        )
        assertEquals(
            listOf("Д", "Б", "В", "Г"),
            PurchaseHintRules.recent(hints).map { it.text },
        )
    }

    @Test
    fun suggestCaseInsensitivePrefixFirstThenRecent() {
        val hints = listOf(
            hint("Продукты", 100, 5),
            hint("Продукты на неделю", 50, 1),
            hint("Закуски", 200, 2),
            hint("Прочее", 300, 1),
            hint("Хлеб и продукты", 400, 1),
        )
        val result = PurchaseHintRules.suggest(hints, "ПРО", 5).map { it.text }
        // Сначала совпадения с начала слова, внутри группы — по свежести.
        assertEquals(
            listOf("Прочее", "Продукты", "Продукты на неделю", "Хлеб и продукты"),
            result,
        )
    }

    @Test
    fun suggestLimitsAndNoMatch() {
        val hints = (1..10).map { hint("товар $it", it.toLong()) }
        assertEquals(5, PurchaseHintRules.suggest(hints, "товар").size)
        assertTrue(PurchaseHintRules.suggest(hints, "нет такого").isEmpty())
        assertTrue(PurchaseHintRules.suggest(hints, "   ").isEmpty())
    }

    @Test
    fun lowerCaseWorksForCyrillic() {
        val hints = listOf(hint("ПРОДУКТЫ", 1))
        assertEquals("продукты", hints.single().normalized)
        assertEquals(1, PurchaseHintRules.suggest(hints, "продук").size)
    }
}
