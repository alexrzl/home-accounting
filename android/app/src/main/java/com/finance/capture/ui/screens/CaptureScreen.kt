package com.finance.capture.ui.screens

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.work.WorkInfo
import androidx.core.content.ContextCompat
import com.finance.capture.media.ReceiptCompressor
import com.finance.capture.ui.camera.CameraState
import com.finance.capture.ui.camera.EmbeddedCameraController
import com.finance.capture.ui.camera.EmbeddedCameraPreview
import com.finance.capture.ui.components.FinanceCard
import com.finance.capture.ui.components.GradientButton
import com.finance.capture.ui.components.Segmented
import com.finance.capture.ui.components.SoftButton
import com.finance.capture.ui.components.StatusChip
import com.finance.capture.ui.icons.FinanceIcons
import com.finance.capture.ui.status.StatusKind
import com.finance.capture.ui.theme.LocalFinanceColors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

/**
 * Домашний экран «Захват»: видоискатель-карточка, одна главная CTA,
 * переключатель «Один/Многостр.» и вторичный ручной ввод (макет 1).
 */
@Composable
fun CaptureScreen(
    pendingCount: Int,
    workState: WorkInfo.State?,
    onPhotoCaptured: (File) -> Unit,
    onOpenFullScreen: () -> Unit,
    onScanMulti: () -> Unit,
    onManualAdd: (Double) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var multiPage by rememberSaveable { mutableStateOf(false) }
    var permissionGranted by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED,
        )
    }
    var capturing by remember { mutableStateOf(false) }
    var cameraMessage by remember { mutableStateOf<String?>(null) }
    val controller = remember { EmbeddedCameraController(context) }
    val cameraState = controller.state
    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        permissionGranted = granted
        cameraMessage = if (granted) null else "Без камеры можно ввести сумму вручную"
    }

    fun requestCameraPermission() {
        permissionLauncher.launch(Manifest.permission.CAMERA)
    }

    fun captureInline() {
        if (capturing) return
        if (cameraState !is CameraState.Ready) {
            cameraMessage = "Камера ещё не готова — попробуйте через секунду"
            return
        }
        capturing = true
        cameraMessage = null
        scope.launch {
            runCatching {
                val file = controller.capture()
                withContext(Dispatchers.IO) { ReceiptCompressor.compress(file) }
                onPhotoCaptured(file)
            }.onFailure { error ->
                cameraMessage = "Не удалось снять фото: ${error.message}"
            }
            capturing = false
        }
    }

    fun primaryAction() {
        when {
            multiPage -> onScanMulti()
            !permissionGranted -> requestCameraPermission()
            cameraState is CameraState.Error -> onOpenFullScreen()
            else -> captureInline()
        }
    }

    val cameraReady = cameraState is CameraState.Ready
    val ctaEnabled = multiPage || !permissionGranted || cameraReady || cameraState is CameraState.Error
    val ctaLabel = when {
        capturing -> "Снимаю…"
        multiPage -> "Сканировать чек"
        !permissionGranted -> "Включить камеру"
        cameraState is CameraState.Error -> "Открыть камеру"
        cameraReady -> "Сканировать чек"
        else -> "Камера запускается…"
    }

    val (chipKind, chipText) = when {
        workState == WorkInfo.State.RUNNING -> StatusKind.Info to "Отправляю…"
        workState == WorkInfo.State.FAILED -> StatusKind.Danger to "Ошибка отправки"
        pendingCount > 0 -> StatusKind.Warning to "$pendingCount в очереди"
        else -> StatusKind.Success to "Синхронизировано"
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp),
    ) {
        Spacer(modifier = Modifier.height(4.dp))
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = "Finance",
                style = MaterialTheme.typography.headlineMedium,
                color = MaterialTheme.colorScheme.onBackground,
            )
            StatusChip(kind = chipKind, text = chipText)
        }

        Spacer(modifier = Modifier.height(14.dp))
        ViewfinderCard(
            permissionGranted = permissionGranted,
            cameraState = cameraState,
            capturing = capturing,
            controller = controller,
            onClick = {
                if (!capturing) {
                    if (!permissionGranted) requestCameraPermission() else onOpenFullScreen()
                }
            },
        )

        Spacer(modifier = Modifier.height(14.dp))
        GradientButton(
            text = ctaLabel,
            icon = FinanceIcons.Camera,
            enabled = ctaEnabled && !capturing,
            onClick = { primaryAction() },
        )

        cameraMessage?.let { message ->
            Spacer(modifier = Modifier.height(6.dp))
            Text(
                text = message,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.error,
            )
        }

        Spacer(modifier = Modifier.height(12.dp))
        Segmented(
            options = listOf("Один", "Многостр."),
            selectedIndex = if (multiPage) 1 else 0,
            onSelect = { multiPage = it == 1 },
        )

        Spacer(modifier = Modifier.height(12.dp))
        ManualEntryCard(onAdd = onManualAdd)

        Spacer(modifier = Modifier.height(18.dp))
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(7.dp),
        ) {
            Icon(
                imageVector = FinanceIcons.Cloud,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
                modifier = Modifier.size(16.dp),
            )
            Text(
                text = "Чеки уходят в облако автоматически",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.8f),
            )
        }
        Spacer(modifier = Modifier.height(24.dp))
    }
}

@Composable
private fun ViewfinderCard(
    permissionGranted: Boolean,
    cameraState: CameraState,
    capturing: Boolean,
    controller: EmbeddedCameraController,
    onClick: () -> Unit,
) {
    val colors = LocalFinanceColors.current
    val density = LocalDensity.current
    val cornerColor = MaterialTheme.colorScheme.primary.copy(alpha = 0.55f)
    val placeholder = Brush.verticalGradient(
        listOf(
            MaterialTheme.colorScheme.primaryContainer,
            lerp(
                MaterialTheme.colorScheme.primaryContainer,
                MaterialTheme.colorScheme.background,
                0.45f,
            ),
        ),
    )
    val showPreview = permissionGranted && cameraState !is CameraState.Error

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(266.dp)
            .clip(RoundedCornerShape(28.dp))
            .then(
                if (showPreview) {
                    Modifier.background(Color.Black)
                } else {
                    Modifier.background(placeholder)
                },
            )
            .clickable(onClick = onClick),
    ) {
        if (showPreview) {
            EmbeddedCameraPreview(
                controller = controller,
                modifier = Modifier.matchParentSize(),
            )
            // Затемнение снизу, чтобы подсказка читалась на любом кадре.
            Box(
                modifier = Modifier
                    .matchParentSize()
                    .background(
                        Brush.verticalGradient(
                            listOf(Color.Transparent, Color.Black.copy(alpha = 0.35f)),
                        ),
                    ),
            )
        } else {
            Icon(
                imageVector = FinanceIcons.Receipt,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.primary.copy(alpha = 0.13f),
                modifier = Modifier
                    .align(Alignment.Center)
                    .size(132.dp),
            )
        }

        Canvas(modifier = Modifier.fillMaxSize()) {
            val inset = with(density) { 16.dp.toPx() }
            val length = with(density) { 26.dp.toPx() }
            val stroke = with(density) { 2.5.dp.toPx() }
            val right = size.width - inset
            val bottom = size.height - inset

            drawLine(cornerColor, Offset(inset, inset), Offset(inset + length, inset), stroke, StrokeCap.Round)
            drawLine(cornerColor, Offset(inset, inset), Offset(inset, inset + length), stroke, StrokeCap.Round)
            drawLine(cornerColor, Offset(right, inset), Offset(right - length, inset), stroke, StrokeCap.Round)
            drawLine(cornerColor, Offset(right, inset), Offset(right, inset + length), stroke, StrokeCap.Round)
            drawLine(cornerColor, Offset(inset, bottom), Offset(inset + length, bottom), stroke, StrokeCap.Round)
            drawLine(cornerColor, Offset(inset, bottom), Offset(inset, bottom - length), stroke, StrokeCap.Round)
            drawLine(cornerColor, Offset(right, bottom), Offset(right - length, bottom), stroke, StrokeCap.Round)
            drawLine(cornerColor, Offset(right, bottom), Offset(right, bottom - length), stroke, StrokeCap.Round)
        }

        Column(
            modifier = Modifier.align(Alignment.Center),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(7.dp),
        ) {
            val hint = when {
                !permissionGranted -> "Включить камеру"
                cameraState is CameraState.Error -> "Камера недоступна"
                cameraState is CameraState.Starting -> "Камера запускается…"
                else -> "Наведите на чек"
            }
            Box(
                modifier = Modifier
                    .clip(RoundedCornerShape(999.dp))
                    .background(MaterialTheme.colorScheme.surface.copy(alpha = 0.72f))
                    .padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                Text(
                    text = hint,
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.onSurface,
                )
            }
            if (!showPreview) {
                Text(
                    text = when {
                        !permissionGranted -> "Нажмите, чтобы разрешить доступ к камере"
                        cameraState is CameraState.Error ->
                            cameraState.message.take(70)
                        else -> "QR ФНС распознаётся автоматически"
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        if (showPreview && cameraState is CameraState.Ready) {
            Box(
                modifier = Modifier
                    .align(Alignment.Center)
                    .padding(top = 92.dp)
                    .fillMaxWidth(0.82f)
                    .height(2.dp)
                    .background(
                        Brush.horizontalGradient(
                            listOf(
                                Color.Transparent,
                                colors.gradient.first().copy(alpha = 0.85f),
                                colors.gradient.first().copy(alpha = 0.2f),
                                Color.Transparent,
                            ),
                        ),
                    ),
            )
        }

        if (capturing) {
            Box(
                modifier = Modifier
                    .matchParentSize()
                    .background(Color.Black.copy(alpha = 0.42f)),
                contentAlignment = Alignment.Center,
            ) {
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    CircularProgressIndicator(
                        color = Color.White,
                        modifier = Modifier.size(28.dp),
                        strokeWidth = 2.5.dp,
                    )
                    Text(
                        text = "Снимаю…",
                        style = MaterialTheme.typography.bodySmall,
                        color = Color.White,
                    )
                }
            }
        }
    }
}

@Suppress("DEPRECATION")
@Composable
private fun ManualEntryCard(onAdd: (Double) -> Unit) {
    var amount by rememberSaveable { mutableStateOf("") }
    var showError by rememberSaveable { mutableStateOf(false) }
    FinanceCard(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = "ВВЕСТИ ВРУЧНУЮ",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                text = "RUB",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier
                    .clip(RoundedCornerShape(7.dp))
                    .background(MaterialTheme.colorScheme.surfaceVariant)
                    .padding(horizontal = 7.dp, vertical = 3.dp),
            )
        }

        Spacer(modifier = Modifier.height(4.dp))
        BasicTextField(
            value = amount,
            onValueChange = { input ->
                amount = input.filter { it.isDigit() || it == '.' || it == ',' }.take(12)
                showError = false
            },
            singleLine = true,
            textStyle = MaterialTheme.typography.displayLarge.copy(
                color = MaterialTheme.colorScheme.onSurface,
            ),
            cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
            modifier = Modifier.fillMaxWidth(),
            decorationBox = { innerTextField ->
                Box {
                    if (amount.isEmpty()) {
                        Text(
                            text = "0 ₽",
                            style = MaterialTheme.typography.displayLarge,
                            color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.45f),
                        )
                    }
                    innerTextField()
                }
            },
        )

        if (showError) {
            Text(
                text = "Введите сумму больше нуля",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.error,
            )
            Spacer(modifier = Modifier.height(6.dp))
        } else {
            Spacer(modifier = Modifier.height(10.dp))
        }

        SoftButton(
            text = "Добавить в очередь",
            onClick = {
                val value = amount.replace(',', '.').toDoubleOrNull()
                if (value != null && value.isFinite() && value > 0.0) {
                    onAdd(value)
                    amount = ""
                    showError = false
                } else {
                    showError = true
                }
            },
            modifier = Modifier.fillMaxWidth(),
        )
    }
}
