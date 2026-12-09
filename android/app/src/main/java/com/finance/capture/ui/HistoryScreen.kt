package com.finance.capture.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.finance.capture.cloud.BatchCard
import com.finance.capture.cloud.StatusRepository
import kotlinx.coroutines.launch

/** Русская подпись статуса батча (неизвестные — как есть). */
fun statusLabel(status: String?): String = when (status) {
    null, "" -> "Ожидает"
    "pending" -> "В очереди"
    "uploaded" -> "Загружен"
    "failed" -> "Ошибка отправки"
    "downloaded" -> "Загружен"
    "validated" -> "Проверен"
    "ocr_pending" -> "Распознавание…"
    "recognized" -> "Распознан"
    "needs_review" -> "Требует проверки"
    "committed" -> "Проведён"
    "cloud_deleted" -> "Удалён из облака"
    "rejected" -> "Отклонён"
    "manual_entry" -> "Ручной ввод"
    "retry_queue" -> "Повтор"
    else -> status
}

/** Экран «Мои чеки» (Спринт 7, FR-AND-04): список батчей + статусы из outbox. */
@Composable
fun HistoryScreen(
    statusRepository: StatusRepository,
    onBack: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val batches by statusRepository.observeBatches().collectAsState(initial = emptyList())
    var updating by remember { mutableStateOf(false) }
    var message by remember { mutableStateOf<String?>(null) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text("Мои чеки", style = MaterialTheme.typography.headlineSmall)

        Button(
            enabled = !updating,
            onClick = {
                scope.launch {
                    updating = true
                    message = runCatching {
                        val result = statusRepository.refresh()
                        buildString {
                            append("Обновлено статусов: ${result.updated}")
                            if (result.failed > 0) {
                                append(", ошибок: ${result.failed}")
                                result.errors.firstOrNull()?.let { append(" ($it)") }
                            }
                        }
                    }.getOrElse { "Ошибка обновления: ${it.message}" }
                    updating = false
                }
            },
        ) {
            Text(if (updating) "Обновление…" else "Обновить статусы")
        }

        message?.let { Text(it, style = MaterialTheme.typography.bodySmall) }

        if (batches.isEmpty()) {
            Text("Загруженных чеков пока нет", style = MaterialTheme.typography.bodyLarge)
        } else {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(batches, key = { it.batchId }) { batch ->
                    BatchRow(batch)
                }
            }
        }

        Button(onClick = onBack) { Text("Назад") }
    }
}

@Composable
private fun BatchRow(batch: BatchCard) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(batch.batchId, style = MaterialTheme.typography.titleSmall)
        Text("Дата: ${batch.date.take(16)}", style = MaterialTheme.typography.bodyMedium)
        Text("Файлов: ${batch.fileCount}", style = MaterialTheme.typography.bodyMedium)
        Text("Статус: ${statusLabel(batch.status)}", style = MaterialTheme.typography.bodyMedium)
        batch.error?.let {
            Text("Ошибка: $it", color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
        }
    }
}
