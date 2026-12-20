package com.finance.capture.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.work.WorkInfo
import com.finance.capture.BuildConfig
import com.finance.capture.ui.components.FinanceCard
import com.finance.capture.ui.components.GradientButton
import com.finance.capture.ui.components.SoftButton
import com.finance.capture.ui.components.StatBlock
import com.finance.capture.ui.components.StatusBadge
import com.finance.capture.ui.status.StatusKind
import com.finance.capture.ui.UpdateCheckButton

/**
 * Экран «Синк» (макет 3): очередь, пара с ПК и обновление в отдельных карточках.
 * Прогресс отправки индетерминированный: UploadWorker не публикует счётчик файлов,
 * а рисовать выдуманные проценты нельзя.
 */
@Composable
fun SyncScreen(
    pendingExpenses: Int,
    pendingPhotos: Int,
    pendingNotes: Int = 0,
    workState: WorkInfo.State?,
    progressDone: Int = -1,
    progressTotal: Int = 0,
    paired: Boolean,
    provider: String,
    onSend: () -> Unit,
    onScanQr: () -> Unit,
) {
    val queueEmpty = pendingExpenses == 0 && pendingPhotos == 0 && pendingNotes == 0
    val running = workState == WorkInfo.State.RUNNING
    val failed = workState == WorkInfo.State.FAILED

    val (badgeKind, badgeText) = when {
        running -> StatusKind.Info to "Отправляю…"
        failed -> StatusKind.Danger to "Ошибка отправки"
        !queueEmpty -> StatusKind.Warning to "Ждёт отправки"
        workState == WorkInfo.State.SUCCEEDED -> StatusKind.Success to "Отправлено"
        else -> StatusKind.Muted to "Очередь пуста"
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp),
    ) {
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = "Синхронизация",
            style = MaterialTheme.typography.headlineMedium,
            color = MaterialTheme.colorScheme.onBackground,
        )

        Spacer(modifier = Modifier.height(14.dp))
        FinanceCard {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "Офлайн-очередь",
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                StatusBadge(kind = badgeKind, text = badgeText)
            }

            Spacer(modifier = Modifier.height(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(30.dp)) {
                StatBlock(value = pendingExpenses.toString(), label = "позиции")
                StatBlock(value = pendingPhotos.toString(), label = "фото")
                StatBlock(value = pendingNotes.toString(), label = "заметки")
            }

            if (running) {
                Spacer(modifier = Modifier.height(12.dp))
                val determinate = progressTotal > 0 && progressDone in 0..progressTotal
                if (determinate) {
                    LinearProgressIndicator(
                        progress = { progressDone.toFloat() / progressTotal },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(8.dp),
                        color = MaterialTheme.colorScheme.primary,
                        trackColor = MaterialTheme.colorScheme.surfaceVariant,
                    )
                    Spacer(modifier = Modifier.height(4.dp))
                    Text(
                        text = "Отправлено $progressDone из $progressTotal файлов",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                } else {
                    LinearProgressIndicator(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(8.dp),
                        color = MaterialTheme.colorScheme.primary,
                        trackColor = MaterialTheme.colorScheme.surfaceVariant,
                    )
                }
            }

            Spacer(modifier = Modifier.height(10.dp))
            Text(
                text = queueHint(queueEmpty, running, failed, workState),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            Spacer(modifier = Modifier.height(12.dp))
            GradientButton(
                text = if (running) "Отправляю…" else "Отправить в облако",
                onClick = onSend,
                enabled = !queueEmpty && !running,
            )
        }

        Spacer(modifier = Modifier.height(12.dp))
        FinanceCard {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "Пара с компьютером",
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                StatusBadge(
                    kind = if (paired) StatusKind.Success else StatusKind.Muted,
                    text = if (paired) "Спарено" else "Не спарено",
                )
            }
            Spacer(modifier = Modifier.height(6.dp))
            Text(
                text = if (paired) {
                    "Ключ E2E активен: чеки уходят в облако в зашифрованном виде."
                } else {
                    "Отсканируйте QR с экрана ПК — чеки будут попадать в общий учёт."
                },
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = "Облако: ${providerLabel(provider)}",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.8f),
            )
            Spacer(modifier = Modifier.height(10.dp))
            SoftButton(
                text = "Сканировать QR с ПК",
                onClick = onScanQr,
                modifier = Modifier.fillMaxWidth(),
            )
        }

        Spacer(modifier = Modifier.height(12.dp))
        FinanceCard {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Column {
                    Text(
                        text = "Обновление",
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Spacer(modifier = Modifier.height(2.dp))
                    Text(
                        text = "Версия ${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                UpdateCheckButton(compact = true, label = "Проверить")
            }
        }

        Spacer(modifier = Modifier.height(24.dp))
        Text(
            text = "Room · CameraX · WorkManager",
            modifier = Modifier.fillMaxWidth(),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
            textAlign = TextAlign.Center,
        )
        Spacer(modifier = Modifier.height(24.dp))
    }
}

private fun queueHint(
    empty: Boolean,
    running: Boolean,
    failed: Boolean,
    state: WorkInfo.State?,
): String = when {
    running -> "WorkManager отправляет батч — можно свернуть приложение."
    failed -> "Отправка не удалась. Повторить можно вручную или дождаться авто-повтора."
    empty -> "Все чеки отправлены. Новые появятся здесь сразу после скана."
    state == WorkInfo.State.ENQUEUED -> "Задача в очереди WorkManager, ждём сеть."
    else -> "Отправка запустится автоматически; можно запустить вручную."
}

private fun providerLabel(provider: String): String = when (provider) {
    "local" -> "локальная папка"
    "webdav" -> "WebDAV"
    "yandex" -> "Яндекс Диск"
    else -> provider
}
