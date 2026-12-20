package com.finance.capture.data

import kotlin.math.round
import java.math.BigDecimal

/**
 * Арифметика для полей суммы: пользователь может ввести не только число, но и
 * выражение — «2 × 150 + 80», «1250 − 70», «(100 + 50) × 2». Поддерживаются
 * +, −, ×, ÷, скобки, унарный минус, десятичная запятая/точка и пробелы.
 * Результат округляется до копеек только в конце вычисления.
 */
object AmountCalculator {
    const val MAX_LENGTH = 48

    private const val OPERATORS = "+−×÷"

    /** Ввод из поля: оставляем цифры, арифметику, разделитель и пробелы. */
    fun sanitizeInput(input: String): String =
        input
            .filter { char ->
                char.isDigit() ||
                    char in ".,+-−–—*/×÷·•()₽" ||
                    char == '\u00A0' ||
                    char.isWhitespace()
            }
            .take(MAX_LENGTH)

    /** Кнопки калькулятора под полем: дописывают знак в конец выражения. */
    fun appendToken(value: String, token: String, maxLength: Int = MAX_LENGTH): String {
        if (token == "⌫") return value.dropLast(1)
        if (token.length == 1 && token in OPERATORS) {
            if (value.isEmpty()) return if (token == "−") token else value
            if (value.last() in OPERATORS) return value.dropLast(1) + token
        }
        if (value.length >= maxLength) return value
        return value + token
    }

    fun hasOperators(input: String): Boolean =
        input.any { it in "+-−–—*/×÷·•()" }

    /** Компактная запись результата для возврата в поле суммы. */
    fun formatInput(value: Double): String {
        val rounded = roundMoney(value)
        if (rounded == 0.0) return "0"
        return BigDecimal.valueOf(rounded)
            .stripTrailingZeros()
            .toPlainString()
            .replace('.', ',')
    }

    /**
     * Возвращает сумму или null, если выражение некорректно/отрицательно.
     * Приоритет операций — как в калькуляторе: × ÷ раньше + −, скобки меняют порядок.
     */
    fun parse(input: String): Double? {
        val normalized = normalize(input)
        if (normalized.isEmpty()) return null
        val value = try {
            Parser(normalized).parse()
        } catch (_: IllegalArgumentException) {
            return null
        }
        if (!value.isFinite() || value < 0.0) return null
        val rounded = roundMoney(value)
        return if (rounded == 0.0) 0.0 else rounded
    }

    private fun normalize(input: String): String {
        return input
            .trim()
            .replace('\u00A0', ' ')
            .filterNot { it.isWhitespace() }
            .replace('−', '-')
            .replace('–', '-')
            .replace('—', '-')
            .replace('×', '*')
            .replace('·', '*')
            .replace('•', '*')
            .replace('÷', '/')
            .replace(',', '.')
            .removeSuffix("₽")
    }

    private fun roundMoney(value: Double): Double = round(value * 100.0) / 100.0

    private class Parser(private val text: String) {
        private var position = 0

        fun parse(): Double {
            val value = parseExpression()
            if (position != text.length) fail()
            return value
        }

        private fun parseExpression(): Double {
            var value = parseTerm()
            while (position < text.length) {
                value = when (text[position]) {
                    '+' -> {
                        position++
                        value + parseTerm()
                    }
                    '-' -> {
                        position++
                        value - parseTerm()
                    }
                    else -> break
                }
            }
            return value
        }

        private fun parseTerm(): Double {
            var value = parseFactor()
            while (position < text.length) {
                value = when (text[position]) {
                    '*' -> {
                        position++
                        value * parseFactor()
                    }
                    '/' -> {
                        position++
                        val divisor = parseFactor()
                        if (divisor == 0.0) fail()
                        value / divisor
                    }
                    else -> break
                }
            }
            return value
        }

        private fun parseFactor(): Double {
            if (position >= text.length) fail()
            return when (text[position]) {
                '+' -> {
                    position++
                    parseFactor()
                }
                '-' -> {
                    position++
                    -parseFactor()
                }
                '(' -> {
                    position++
                    val value = parseExpression()
                    if (position >= text.length || text[position] != ')') fail()
                    position++
                    value
                }
                else -> parseNumber()
            }
        }

        private fun parseNumber(): Double {
            val start = position
            var seenDot = false
            while (position < text.length) {
                val char = text[position]
                if (char.isDigit()) {
                    position++
                } else if (char == '.' && !seenDot) {
                    seenDot = true
                    position++
                } else {
                    break
                }
            }
            if (start == position) fail()
            val token = text.substring(start, position)
            if (token == ".") fail()
            val value = token.toDoubleOrNull() ?: fail()
            if (!value.isFinite()) fail()
            return value
        }

        private fun fail(): Nothing = throw IllegalArgumentException("invalid amount expression")
    }
}
