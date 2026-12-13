package com.finance.capture.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.finance.capture.BuildConfig
import com.finance.capture.update.CheckResult
import com.finance.capture.update.UpdateChecker
import com.finance.capture.update.UpdateInstaller
import com.finance.capture.update.UpdateManifest
import com.finance.capture.update.UpdateResult
import kotlinx.coroutines.launch
import java.io.File

private sealed interface UpdateUiState {
    object Idle : UpdateUiState
    object Checking : UpdateUiState
    data class NoUpdate(val current: String, val latest: String) : UpdateUiState
    data class UpdateAvailable(val version: String, val notes: String, val manifest: UpdateManifest) : UpdateUiState
    data class Downloading(val version: String, val notes: String, val manifest: UpdateManifest) : UpdateUiState
    data class Failed(val message: String) : UpdateUiState
}

/**
 * Кнопка «Проверить обновление» с диалогами (FR-AND-07). Не блокирует UI (IO-корутины).
 * [compact] — вариант для карточек «Синк»/«Ещё»: outline-кнопка без растягивания на всю ширину.
 */
@Composable
fun UpdateCheckButton(
    modifier: Modifier = Modifier,
    label: String = "Проверить обновление",
    compact: Boolean = false,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var state by remember { mutableStateOf<UpdateUiState>(UpdateUiState.Idle) }
    val checker = remember {
        UpdateChecker(
            manifestUrl = BuildConfig.UPDATE_MANIFEST_URL,
            currentVersion = BuildConfig.VERSION_NAME,
            pubkeyHex = BuildConfig.UPDATE_PUBKEY_HEX,
        )
    }

    fun download(manifest: UpdateManifest, version: String, notes: String) {
        scope.launch {
            state = UpdateUiState.Downloading(version, notes, manifest)
            val result = checker.download(manifest, File(context.cacheDir, "updates"))
            state = when (result) {
                is UpdateResult.Available -> {
                    val error = UpdateInstaller.install(context, result.file)
                    if (error != null) {
                        UpdateUiState.Failed(error)
                    } else {
                        UpdateUiState.Idle
                    }
                }
                is UpdateResult.Error -> UpdateUiState.Failed(result.message)
                is UpdateResult.NoUpdate -> UpdateUiState.Idle
            }
        }
    }

    Column(modifier = modifier) {
        val onClick: () -> Unit = {
            scope.launch {
                state = UpdateUiState.Checking
                val result = checker.check()
                state = when (result) {
                    is CheckResult.NoUpdate -> UpdateUiState.NoUpdate(result.current, result.latest)
                    is CheckResult.UpdateAvailable ->
                        UpdateUiState.UpdateAvailable(result.version, result.notes, result.manifest)
                    is CheckResult.Error -> UpdateUiState.Failed(result.message)
                }
            }
        }
        val enabled = state !is UpdateUiState.Checking && state !is UpdateUiState.Downloading
        if (compact) {
            OutlinedButton(onClick = onClick, enabled = enabled) {
                Text(label, style = MaterialTheme.typography.labelMedium)
            }
        } else {
            Button(
                onClick = onClick,
                enabled = enabled,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(label)
            }
        }

        when (val s = state) {
            is UpdateUiState.Checking -> StatusRow("Проверка обновлений…")
            is UpdateUiState.Downloading -> StatusRow("Скачивание ${s.version}…")
            else -> Unit
        }
    }

    when (val s = state) {
        is UpdateUiState.NoUpdate -> AlertDialog(
            onDismissRequest = { state = UpdateUiState.Idle },
            title = { Text("Обновлений нет") },
            text = { Text("Текущая версия: ${s.current}\nПоследняя версия: ${s.latest}") },
            confirmButton = { TextButton(onClick = { state = UpdateUiState.Idle }) { Text("OK") } },
        )

        is UpdateUiState.UpdateAvailable -> AlertDialog(
            onDismissRequest = { state = UpdateUiState.Idle },
            title = { Text("Доступно обновление ${s.version}") },
            text = {
                Column {
                    Text("Текущая версия: ${BuildConfig.VERSION_NAME}")
                    Text("Новая версия: ${s.version}")
                    if (s.notes.isNotBlank()) Text(s.notes)
                }
            },
            confirmButton = {
                TextButton(onClick = { download(s.manifest, s.version, s.notes) }) {
                    Text("Скачать и установить")
                }
            },
            dismissButton = { TextButton(onClick = { state = UpdateUiState.Idle }) { Text("Отмена") } },
        )

        is UpdateUiState.Failed -> AlertDialog(
            onDismissRequest = { state = UpdateUiState.Idle },
            title = { Text("Ошибка обновления") },
            text = { Text(s.message) },
            confirmButton = { TextButton(onClick = { state = UpdateUiState.Idle }) { Text("OK") } },
        )

        else -> Unit
    }
}

@Composable
private fun StatusRow(text: String) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        CircularProgressIndicator(modifier = Modifier.size(16.dp))
        Text(text, style = MaterialTheme.typography.bodySmall)
    }
}
