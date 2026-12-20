package com.finance.capture.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AmountCalculatorTest {
    @Test
    fun sumsAndMultipliesWithCalculatorPrecedence() {
        assertEquals(380.0, AmountCalculator.parse("2 × 150 + 80")!!, 0.0001)
        assertEquals(380.0, AmountCalculator.parse("80+2*150")!!, 0.0001)
        assertEquals(20.0, AmountCalculator.parse("150 − 100 − 30")!!, 0.0001)
        assertEquals(40.0, AmountCalculator.parse("100/5*2")!!, 0.0001)
        assertEquals(1250.0, AmountCalculator.parse("(1 000 + 250) × 1")!!, 0.0001)
    }

    @Test
    fun parenthesesDecimalsCommasAndRubleSuffix() {
        assertEquals(300.0, AmountCalculator.parse("(100+50)*2")!!, 0.0001)
        assertEquals(112.5, AmountCalculator.parse("0,5 × 200 + 12,50")!!, 0.0001)
        assertEquals(1250.5, AmountCalculator.parse("1 250,50 ₽")!!, 0.0001)
        assertEquals(0.3, AmountCalculator.parse("0.1+0.2")!!, 0.0001)
        assertEquals(2.0, AmountCalculator.parse(".5*4")!!, 0.0001)
    }

    @Test
    fun allowsIntermediateNegativeButRejectsNegativeFinalAmount() {
        assertEquals(50.0, AmountCalculator.parse("100−50")!!, 0.0001)
        assertEquals(100.0, AmountCalculator.parse("-(20)+120")!!, 0.0001)
        assertNull(AmountCalculator.parse("50−100"))
        assertNull(AmountCalculator.parse("-5"))
    }

    @Test
    fun rejectsMalformedExpressionsAndDivisionByZero() {
        for (input in listOf("", " ", "2+", "*2", "2**3", "1/0", "(2+3", "2+3)", "abc", "2..3")) {
            assertNull("expected null for '$input'", AmountCalculator.parse(input))
        }
    }

    @Test
    fun sanitizerAndOperatorButtonsKeepExpressionEditable() {
        assertTrue(AmountCalculator.sanitizeInput("2×150 + 80 abc ₽") == "2×150 + 80  ₽")
        assertEquals("2×", AmountCalculator.appendToken("2+", "×"))
        assertEquals("2×150", AmountCalculator.appendToken("2×15", "0"))
        assertEquals("1", AmountCalculator.appendToken("12", "⌫"))
        assertEquals("−", AmountCalculator.appendToken("", "−"))
        assertEquals("", AmountCalculator.appendToken("", "×"))
        assertTrue(AmountCalculator.hasOperators("2×150+80"))
        assertFalse(AmountCalculator.hasOperators("1250,50"))
        assertEquals(AmountCalculator.MAX_LENGTH, AmountCalculator.sanitizeInput("1".repeat(100)).length)
    }

    @Test
    fun resultIsFormattedForReturningToField() {
        assertEquals("380", AmountCalculator.formatInput(380.0))
        assertEquals("112,5", AmountCalculator.formatInput(112.5))
        assertEquals("1250,5", AmountCalculator.formatInput(1250.5))
        assertEquals("0", AmountCalculator.formatInput(0.0))
    }
}
