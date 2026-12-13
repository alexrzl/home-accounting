package com.finance.capture.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ExpenseSummaryParserTest {

    @Test
    fun parsesMonthsAndCategories() {
        val summary = ExpenseSummaryParser.parse(
            """
            {
              "schema_version": 1,
              "base_currency": "RUB",
              "months": [
                {
                  "month": "2026-12",
                  "total": 150.0,
                  "categories": [
                    {"name": "Продукты", "amount": 100.0, "color": "#5B3DF5"},
                    {"name": "Без категории", "amount": 50.0}
                  ]
                },
                {"month": "2026-11", "total": 10.0, "categories": []}
              ]
            }
            """.trimIndent(),
        )

        assertEquals("RUB", summary.baseCurrency)
        assertEquals(2, summary.months.size)
        val december = summary.forMonth("2026-12")
        assertEquals(150.0, december!!.total, 0.001)
        assertEquals(2, december.categories.size)
        assertEquals("Продукты", december.categories[0].name)
        assertEquals(100.0, december.categories[0].amount, 0.001)
        assertEquals("#5B3DF5", december.categories[0].color)
        assertNull(december.categories[1].color)
        assertNull(summary.forMonth("2025-01"))
    }

    @Test
    fun emptySummaryIsValid() {
        val summary = ExpenseSummaryParser.parse("""{"base_currency":"RUB","months":[]}""")
        assertEquals("RUB", summary.baseCurrency)
        assertEquals(0, summary.months.size)
    }
}
