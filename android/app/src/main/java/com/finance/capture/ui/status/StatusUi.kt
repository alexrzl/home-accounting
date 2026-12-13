package com.finance.capture.ui.status

import androidx.compose.runtime.Composable
import com.finance.capture.ui.theme.LocalFinanceColors
import com.finance.capture.ui.theme.StatusColor
import java.time.Instant
import java.time.OffsetDateTime
import java.time.ZoneId

/** Визуальная группа статуса батча (совпадает с бейджами макета). */
enum class BatchGroup { Uploaded, Pending, Error, Review }

enum class StatusKind { Success, Warning, Danger, Info, Muted }

/** Русская подпись статуса батча; неизвестные статусы показываем как есть. */
fun statusLabel(status: String?): String = when (status) {
    null, "" -> "Ожидает"
    "pending" -> "В очереди"
    "uploaded", "downloaded" -> "Загружен"
    "failed" -> "Ошибка"
    "validated" -> "Проверен"
    "ocr_pending" -> "Распознавание…"
    "recognized" -> "Распознан"
    "needs_review" -> "Проверить"
    "committed" -> "Проведён"
    "cloud_deleted" -> "Удалён из облака"
    "rejected" -> "Отклонён"
    "manual_entry" -> "Ручной ввод"
    "retry_queue" -> "Повтор"
    else -> status
}

fun statusGroup(status: String?): BatchGroup = when (status) {
    "failed" -> BatchGroup.Error
    "uploaded", "downloaded", "committed", "cloud_deleted" -> BatchGroup.Uploaded
    "validated", "ocr_pending", "recognized", "needs_review" -> BatchGroup.Review
    else -> BatchGroup.Pending
}

fun statusKind(group: BatchGroup): StatusKind = when (group) {
    BatchGroup.Uploaded -> StatusKind.Success
    BatchGroup.Pending -> StatusKind.Warning
    BatchGroup.Error -> StatusKind.Danger
    BatchGroup.Review -> StatusKind.Info
}

@Composable
fun statusPalette(kind: StatusKind): StatusColor = with(LocalFinanceColors.current) {
    when (kind) {
        StatusKind.Success -> success
        StatusKind.Warning -> warning
        StatusKind.Danger -> danger
        StatusKind.Info -> info
        StatusKind.Muted -> muted
    }
}

private val MONTHS = arrayOf(
    "янв", "фев", "мар", "апр", "мая", "июн",
    "июл", "авг", "сен", "окт", "ноя", "дек",
)

private fun format(zoned: java.time.ZonedDateTime): String {
    val hour = zoned.hour.toString().padStart(2, '0')
    val minute = zoned.minute.toString().padStart(2, '0')
    return "${zoned.dayOfMonth} ${MONTHS[zoned.monthValue - 1]}, $hour:$minute"
}

/**
 * Дата батча приходит либо как Instant (локальные строки), либо как
 * offset-aware RFC3339 от ПК; иначе показываем сырое значение без падения.
 */
fun formatBatchDate(raw: String): String {
    if (raw.isBlank()) return "Дата неизвестна"
    return runCatching {
        format(Instant.parse(raw).atZone(ZoneId.systemDefault()))
    }.getOrElse {
        runCatching {
            format(OffsetDateTime.parse(raw).atZoneSameInstant(ZoneId.systemDefault()))
        }.getOrDefault(raw.take(16).replace('T', ' '))
    }
}

fun filesLabel(count: Int): String = when {
    count % 10 == 1 && count % 100 != 11 -> "$count файл"
    count % 10 in 2..4 && count % 100 !in 12..14 -> "$count файла"
    else -> "$count файлов"
}

/** Существительное «чек» в нужной форме: 1 чек, 2 чека, 5 чеков. */
fun receiptWord(count: Int): String = when {
    count % 10 == 1 && count % 100 != 11 -> "чек"
    count % 10 in 2..4 && count % 100 !in 12..14 -> "чека"
    else -> "чеков"
}
