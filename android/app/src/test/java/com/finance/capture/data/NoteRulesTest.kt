package com.finance.capture.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class NoteRulesTest {
    @Test
    fun parsesAmountWithCommaSpacesAndRubleSuffix() {
        assertEquals(1250.5, NoteRules.parseAmount("1 250,50 ₽")!!, 0.0001)
        assertEquals(1180.0, NoteRules.parseAmount("1180.00")!!, 0.0001)
        assertEquals(0.0, NoteRules.parseAmount("0")!!, 0.0001)
        assertNull(NoteRules.parseAmount(""))
        assertNull(NoteRules.parseAmount("-5"))
        assertNull(NoteRules.parseAmount("abc"))
        assertNull(NoteRules.parseAmount("NaN"))
    }

    @Test
    fun normalizesTagsWithoutHashesAndDeduplicates() {
        val tags = NoteRules.normalizeTags(listOf("#Пятёрочка", "пятёрочка", " неделя ", "#", ""))
        assertEquals(listOf("Пятёрочка", "неделя"), tags)
        assertEquals(tags, NoteRules.tagsFromJson(NoteRules.tagsToJson(tags)))
    }

    @Test
    fun currentAmountFollowsLatestCorrectionAndKeepsHistory() {
        val sends = listOf(
            NoteSendEntity(
                id = "purchase",
                noteId = "n",
                noteTitle = "Продукты",
                kind = NoteSendEntity.KIND_PURCHASE,
                amount = 1250.0,
                date = "2026-12-20",
                createdAt = "2026-12-20T19:42:00Z",
            ),
            NoteSendEntity(
                id = "corr-1",
                noteId = "n",
                noteTitle = "Продукты",
                kind = NoteSendEntity.KIND_CORRECTION,
                parentId = "purchase",
                amount = 1180.0,
                previousAmount = 1250.0,
                delta = -70.0,
                date = "2026-12-20",
                createdAt = "2026-12-20T20:14:00Z",
            ),
            NoteSendEntity(
                id = "corr-2",
                noteId = "n",
                noteTitle = "Продукты",
                kind = NoteSendEntity.KIND_CORRECTION,
                parentId = "purchase",
                amount = 1200.0,
                previousAmount = 1180.0,
                delta = 20.0,
                date = "2026-12-20",
                createdAt = "2026-12-20T21:00:00Z",
            ),
        )
        val purchase = sends.first()
        assertEquals(listOf("corr-1", "corr-2"), NoteRules.correctionsFor("purchase", sends).map { it.id })
        assertEquals(1200.0, NoteRules.currentAmount(purchase, sends), 0.0001)
        assertEquals(1200.0, NoteRules.amountBeforeCorrection(purchase, sends), 0.0001)
        assertEquals(1250.0, NoteRules.currentAmount(purchase, listOf(purchase)), 0.0001)
        assertTrue(NoteRules.correctionsFor("missing", sends).isEmpty())
        assertFalse(sends.any { it.id == "corr-1" && it.delta == 0.0 })
    }
}
