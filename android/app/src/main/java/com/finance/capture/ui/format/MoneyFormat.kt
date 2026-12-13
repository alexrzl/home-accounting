package com.finance.capture.ui.format

import java.text.NumberFormat
import java.util.Locale

private val MONTHS = arrayOf(
    "январь", "февраль", "март", "апрель", "май", "июнь",
    "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь",
)

/** Сумма в базовой валюте: «12 480 ₽». Для неизвестной валюты — её код. */
fun formatMoney(amount: Double, currency: String): String {
    val format = NumberFormat.getNumberInstance(Locale.forLanguageTag("ru")).apply {
        maximumFractionDigits = 2
        minimumFractionDigits = if (amount % 1.0 == 0.0) 0 else 2
    }
    val symbol = when (currency.uppercase(Locale.ROOT)) {
        "RUB" -> "₽"
        "USD" -> "$"
        "EUR" -> "€"
        "KZT" -> "₸"
        "BYN" -> "Br"
        "UAH" -> "₴"
        else -> currency
    }
    return "${format.format(amount)}\u00A0$symbol"
}

/** «2026-12» → «декабрь». Неизвестный формат возвращаем как есть. */
fun monthName(month: String): String {
    val index = month.substringAfter('-', "").toIntOrNull()?.minus(1) ?: return month
    return MONTHS.getOrNull(index) ?: month
}

fun percentOf(part: Double, total: Double): Int =
    if (total <= 0.0) 0 else ((part / total) * 100).toInt().coerceIn(0, 100)
