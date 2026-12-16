package com.finance.capture.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import com.finance.capture.BuildConfig
import com.finance.capture.ui.components.FinanceCard
import com.finance.capture.ui.components.SectionLabel
import com.finance.capture.ui.components.Segmented
import com.finance.capture.ui.icons.FinanceIcons
import com.finance.capture.ui.theme.ThemeMode
import com.finance.capture.ui.UpdateCheckButton

/** Экран «Ещё» (макет 4): тема, данные, о приложении и техдетали. */
@Composable
fun MoreScreen(
    themeMode: ThemeMode,
    onThemeModeChange: (ThemeMode) -> Unit,
    totalExpenses: Int,
    totalPhotos: Int,
    provider: String,
    encrypted: Boolean,
    memberId: String,
) {
    val modes = listOf(ThemeMode.Light, ThemeMode.Dark, ThemeMode.System)
    var showDiagnostics by rememberSaveable { mutableStateOf(false) }
    var showTech by rememberSaveable { mutableStateOf(false) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp),
    ) {
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = "Ещё",
            style = MaterialTheme.typography.headlineMedium,
            color = MaterialTheme.colorScheme.onBackground,
        )

        Spacer(modifier = Modifier.height(18.dp))
        SectionLabel("Внешний вид")
        Spacer(modifier = Modifier.height(8.dp))
        Segmented(
            options = listOf("Светлая", "Тёмная", "Системная"),
            selectedIndex = modes.indexOf(themeMode).coerceAtLeast(0),
            onSelect = { onThemeModeChange(modes[it]) },
        )

        Spacer(modifier = Modifier.height(18.dp))
        SectionLabel("Данные")
        Spacer(modifier = Modifier.height(8.dp))
        FinanceCard(padding = 0.dp) {
            MoreRow(
                title = "Фото в базе",
                subtitle = "включая отправленные",
                value = totalPhotos.toString(),
            )
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            MoreRow(
                title = "Позиции в базе",
                subtitle = "ручной ввод и импорт",
                value = totalExpenses.toString(),
            )
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            MoreRow(
                title = "Диагностика",
                subtitle = "облако, ключ E2E, участник",
                onClick = { showDiagnostics = true },
            )
        }

        Spacer(modifier = Modifier.height(18.dp))
        SectionLabel("О приложении")
        Spacer(modifier = Modifier.height(8.dp))
        FinanceCard(padding = 0.dp) {
            MoreRow(
                title = "Версия",
                value = "${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})",
            )
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Обновления",
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    Text(
                        text = "канал GitHub Releases",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                UpdateCheckButton(compact = true, label = "Проверить")
            }
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            MoreRow(
                title = "Технические детали",
                subtitle = "Room, CameraX, WorkManager, ML Kit",
                onClick = { showTech = !showTech },
            )
            if (showTech) {
                Text(
                    text = "Room-очередь хранит позиции и фото до отправки. CameraX делает снимок, " +
                        "ML Kit Document Scanner — авто-обрезку и многостраничный скан. " +
                        "WorkManager отправляет батч в облако и повторяет попытку при обрыве. " +
                        "Ключ E2E хранится в Android Keystore, секреты в интерфейс не выводятся.",
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        Spacer(modifier = Modifier.height(28.dp))
        Text(
            text = "Finance · ${BuildConfig.VERSION_NAME}",
            modifier = Modifier.fillMaxWidth(),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
        )
        Spacer(modifier = Modifier.height(24.dp))
    }

    if (showDiagnostics) {
        AlertDialog(
            onDismissRequest = { showDiagnostics = false },
            title = { Text("Диагностика") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("Облако: ${providerLabel(provider)}", style = MaterialTheme.typography.bodyMedium)
                    Text(
                        "Шифрование E2E: ${if (encrypted) "включено" else "выключено"}",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Text(
                        "Участник: $memberId",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    Text(
                        "Секреты (token, ключ семьи) не показываются.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = { showDiagnostics = false }) { Text("OK") }
            },
        )
    }
}

@Composable
private fun MoreRow(
    title: String,
    subtitle: String? = null,
    value: String? = null,
    onClick: (() -> Unit)? = null,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .then(
                if (onClick != null) {
                    Modifier.clickable(onClick = onClick)
                } else {
                    Modifier
                },
            )
            .padding(horizontal = 16.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleSmall,
                color = MaterialTheme.colorScheme.onSurface,
            )
            if (subtitle != null) {
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        if (value != null) {
            Text(
                text = value,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        if (onClick != null) {
            Icon(
                imageVector = FinanceIcons.ChevronRight,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.6f),
                modifier = Modifier.size(18.dp),
            )
        }
    }
}

private fun providerLabel(provider: String): String = when (provider) {
    "local" -> "локальная папка"
    "webdav" -> "WebDAV"
    "yandex" -> "Яндекс Диск"
    else -> provider
}
