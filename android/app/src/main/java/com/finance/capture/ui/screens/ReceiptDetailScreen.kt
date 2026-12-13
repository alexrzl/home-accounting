package com.finance.capture.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import com.finance.capture.cloud.BatchCard
import com.finance.capture.cloud.StatusRepository
import com.finance.capture.ui.components.FinanceCard
import com.finance.capture.ui.components.SoftButton
import com.finance.capture.ui.components.StatusBadge
import com.finance.capture.ui.format.formatMoney
import com.finance.capture.ui.icons.FinanceIcons
import com.finance.capture.ui.status.BatchGroup
import com.finance.capture.ui.status.filesLabel
import com.finance.capture.ui.status.formatBatchDate
import com.finance.capture.ui.status.statusGroup
import com.finance.capture.ui.status.statusKind
import com.finance.capture.ui.status.statusLabel
import kotlinx.coroutines.launch

/**
 * Деталь чека (макет 4.1): только данные BatchCard — дата, файлы, статус, ошибка.
 * Ни суммы, ни шагов с таймстемпами: их нет в outbox, а выдумывать нельзя.
 */
@Composable
fun ReceiptDetailScreen(
    batch: BatchCard,
    repository: StatusRepository?,
    onBack: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf<String?>(null) }

    val group = statusGroup(batch.status)
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .verticalScroll(rememberScrollState())
            .statusBarsPadding()
            .navigationBarsPadding()
            .padding(horizontal = 20.dp),
    ) {
        Spacer(modifier = Modifier.height(4.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = onBack) {
                Icon(
                    imageVector = FinanceIcons.Back,
                    contentDescription = "Назад",
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Text(
                text = "Чек",
                style = MaterialTheme.typography.headlineSmall,
                color = MaterialTheme.colorScheme.onBackground,
            )
        }

        Spacer(modifier = Modifier.height(10.dp))
        FinanceCard {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                StatusBadge(kind = statusKind(group), text = statusLabel(batch.status))
                Text(
                    text = formatBatchDate(batch.date),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Spacer(modifier = Modifier.height(10.dp))
            val amount = batch.total
            Text(
                text = if (amount != null) {
                    formatMoney(amount, batch.currency ?: "RUB")
                } else {
                    filesLabel(batch.fileCount)
                },
                style = if (amount != null) {
                    MaterialTheme.typography.displayLarge
                } else {
                    MaterialTheme.typography.headlineMedium
                },
                color = MaterialTheme.colorScheme.onSurface,
            )
            Spacer(modifier = Modifier.height(2.dp))
            Text(
                text = if (amount != null) {
                    "${filesLabel(batch.fileCount)} · батч ${batch.batchId.take(8)}…"
                } else {
                    "Батч ${batch.batchId.take(8)}…"
                },
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }

        Spacer(modifier = Modifier.height(12.dp))
        FinanceCard {
            StatusTimeline(
                reached = timelineReached(batch.status),
                failed = group == BatchGroup.Error,
            )
        }

        if (batch.categories.isNotEmpty()) {
            Spacer(modifier = Modifier.height(12.dp))
            FinanceCard {
                Text(
                    text = "Категории",
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Spacer(modifier = Modifier.height(6.dp))
                batch.categories.forEach { category ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            text = category.name,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurface,
                        )
                        Text(
                            text = formatMoney(category.amount, batch.currency ?: "RUB"),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    Spacer(modifier = Modifier.height(4.dp))
                }
            }
        }

        if (batch.error != null) {
            Spacer(modifier = Modifier.height(12.dp))
            FinanceCard {
                Text(
                    text = "Ошибка",
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.error,
                )
                Spacer(modifier = Modifier.height(4.dp))
                Text(
                    text = batch.error,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        if (message != null) {
            Spacer(modifier = Modifier.height(10.dp))
            Text(
                text = message!!,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }

        Spacer(modifier = Modifier.height(14.dp))
        SoftButton(
            text = if (refreshing) "Обновляю…" else "Обновить статус",
            enabled = repository != null && !refreshing,
            onClick = {
                val target = repository ?: return@SoftButton
                scope.launch {
                    refreshing = true
                    message = runCatching {
                        val result = target.refresh()
                        buildString {
                            append("Обновлено статусов: ${result.updated}")
                            if (result.failed > 0) append(", ошибок: ${result.failed}")
                        }
                    }.getOrElse { "Не удалось обновить: ${it.message}" }
                    refreshing = false
                }
            },
            modifier = Modifier.fillMaxWidth(),
        )

        Spacer(modifier = Modifier.height(10.dp))
        Text(
            text = if (batch.total == null) {
                "Сумма, магазин и позиции появятся здесь, когда ПК обработает чек. " +
                    "На телефоне чек доступен только для просмотра."
            } else {
                "Магазин и позиции появятся, когда ПК пришлёт эту информацию. " +
                    "На телефоне чек доступен только для просмотра."
            },
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.85f),
        )
        Spacer(modifier = Modifier.height(24.dp))
    }
}

private fun timelineReached(status: String?): Int = when (status) {
    "committed", "cloud_deleted" -> 3
    "needs_review", "recognized", "validated", "ocr_pending" -> 2
    "uploaded", "downloaded" -> 1
    else -> 0
}

@Composable
private fun StatusTimeline(reached: Int, failed: Boolean) {
    val steps = listOf(
        "Создан",
        "Отправлен в облако",
        "Обработан на ПК",
        "Проведён в учёте",
    )
    Column {
        steps.forEachIndexed { index, step ->
            val failedStep = failed && index == 0
            val done = index <= reached && !failedStep
            Row {
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    modifier = Modifier.size(width = 14.dp, height = 40.dp),
                ) {
                    Box(
                        modifier = Modifier
                            .size(9.dp)
                            .clip(CircleShape)
                            .background(
                                when {
                                    failedStep -> MaterialTheme.colorScheme.error
                                    done -> MaterialTheme.colorScheme.primary
                                    else -> MaterialTheme.colorScheme.outline
                                },
                            ),
                    )
                    if (index < steps.lastIndex) {
                        Box(
                            modifier = Modifier
                                .size(width = 2.dp, height = 31.dp)
                                .background(
                                    if (index < reached) {
                                        MaterialTheme.colorScheme.primary.copy(alpha = 0.45f)
                                    } else {
                                        MaterialTheme.colorScheme.outlineVariant
                                    },
                                ),
                        )
                    }
                }
                Spacer(modifier = Modifier.size(10.dp))
                Text(
                    text = step,
                    style = if (done || failedStep) {
                        MaterialTheme.typography.titleSmall
                    } else {
                        MaterialTheme.typography.bodySmall
                    },
                    color = if (failedStep) {
                        MaterialTheme.colorScheme.error
                    } else if (done) {
                        MaterialTheme.colorScheme.onSurface
                    } else {
                        MaterialTheme.colorScheme.onSurfaceVariant
                    },
                    modifier = Modifier.padding(top = 0.dp),
                )
            }
        }
    }
}
