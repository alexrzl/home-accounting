package com.finance.capture.ui.screens

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.work.WorkInfo
import com.finance.capture.data.AmountCalculator
import com.finance.capture.data.PurchaseHint
import com.finance.capture.data.PurchaseHintRules
import com.finance.capture.media.ReceiptCompressor
import com.finance.capture.ui.camera.CameraState
import com.finance.capture.ui.camera.EmbeddedCameraController
import com.finance.capture.ui.camera.EmbeddedCameraPreview
import com.finance.capture.ui.components.CalculatorDialog
import com.finance.capture.ui.components.FinanceCard
import com.finance.capture.ui.components.GradientButton
import com.finance.capture.ui.components.Segmented
import com.finance.capture.ui.components.SoftButton
import com.finance.capture.ui.components.StatusChip
import com.finance.capture.ui.format.formatMoney
import com.finance.capture.ui.icons.FinanceIcons
import com.finance.capture.ui.status.StatusKind
import com.finance.capture.ui.theme.LocalFinanceColors
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

/**
 * Домашний экран «Захват»: видоискатель-карточка, одна главная CTA,
 * переключатель «Один/Многостр.» и вторичный ручной ввод (макет 1).
 *
 * Камера по умолчанию выключена, включается кнопкой, останавливается вручную
 * и автоматически после успешного снимка (утверждено 2026-12-14).
 */
@Composable
fun CaptureScreen(
    pendingCount: Int,
    workState: WorkInfo.State?,
    hintHistory: List<PurchaseHint>,
    onPhotoCaptured: (File) -> Unit,
    onOpenFullScreen: () -> Unit,
    onScanMulti: () -> Unit,
    onManualAdd: suspend (Double, String?) -> Boolean,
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
    var cameraOn by remember { mutableStateOf(false) }
    var capturing by remember { mutableStateOf(false) }
    var cameraMessage by remember { mutableStateOf<String?>(null) }
    val controller = remember { EmbeddedCameraController(context) }
    val cameraState = controller.state
    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        permissionGranted = granted
        if (granted) {
            cameraOn = true
            cameraMessage = null
        } else {
            cameraMessage = "Без камеры можно ввести сумму вручную"
        }
    }

    fun requestCameraPermission() {
        permissionLauncher.launch(Manifest.permission.CAMERA)
    }

    fun startCamera() {
        cameraMessage = null
        if (permissionGranted) {
            cameraOn = true
        } else {
            requestCameraPermission()
        }
    }

    fun stopCamera() {
        cameraOn = false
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
            }.onSuccess {
                // Камера выключается после использования; предпросмотр
                // освобождается при выходе EmbeddedCameraPreview из композиции.
                cameraOn = false
                cameraMessage = null
            }.onFailure { error ->
                cameraMessage = "Не удалось снять фото: ${error.message}"
            }
            capturing = false
        }
    }

    fun primaryAction() {
        when {
            multiPage -> {
                cameraOn = false
                onScanMulti()
            }
            !cameraOn -> startCamera()
            cameraState is CameraState.Error -> onOpenFullScreen()
            else -> captureInline()
        }
    }

    val cameraReady = cameraOn && cameraState is CameraState.Ready
    val ctaEnabled = multiPage || !cameraOn || cameraReady || cameraState is CameraState.Error
    val ctaLabel = when {
        capturing -> "Снимаю…"
        multiPage -> "Сканировать чек"
        !cameraOn -> "Включить камеру"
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
            cameraOn = cameraOn,
            cameraState = cameraState,
            capturing = capturing,
            controller = controller,
            onClick = {
                if (!capturing) {
                    when {
                        !permissionGranted -> requestCameraPermission()
                        !cameraOn -> cameraOn = true
                        else -> onOpenFullScreen()
                    }
                }
            },
            onStopCamera = { stopCamera() },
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
            onSelect = { index ->
                multiPage = index == 1
                // ML Kit-сканер нашу камеру не использует; после возврата она должна быть выключена.
                if (multiPage) cameraOn = false
            },
        )

        Spacer(modifier = Modifier.height(12.dp))
        ManualEntryCard(hints = hintHistory, onAdd = onManualAdd)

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
    cameraOn: Boolean,
    cameraState: CameraState,
    capturing: Boolean,
    controller: EmbeddedCameraController,
    onClick: () -> Unit,
    onStopCamera: () -> Unit,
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
    val showPreview = cameraOn && permissionGranted && cameraState !is CameraState.Error
    val errorState = cameraState as? CameraState.Error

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
                errorState != null -> "Камера недоступна"
                !cameraOn -> "Камера выключена"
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
                        errorState != null -> errorState.message.take(70)
                        !cameraOn && !permissionGranted ->
                            "Нажмите, чтобы разрешить доступ к камере"
                        !cameraOn -> "Включите, чтобы сканировать чек"
                        else -> "QR ФНС распознаётся автоматически"
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        if (showPreview && !capturing) {
            Row(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(12.dp)
                    .clip(RoundedCornerShape(999.dp))
                    .background(MaterialTheme.colorScheme.surface.copy(alpha = 0.92f))
                    .clickable(onClick = onStopCamera)
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Icon(
                    imageVector = FinanceIcons.Close,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurface,
                    modifier = Modifier.size(14.dp),
                )
                Text(
                    text = "Выключить камеру",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurface,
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

@OptIn(ExperimentalLayoutApi::class, ExperimentalFoundationApi::class)
@Suppress("DEPRECATION")
@Composable
private fun ManualEntryCard(
    hints: List<PurchaseHint>,
    onAdd: suspend (Double, String?) -> Boolean,
) {
    val scope = rememberCoroutineScope()
    val focusManager = LocalFocusManager.current
    var amount by rememberSaveable { mutableStateOf("") }
    var showCalculator by rememberSaveable { mutableStateOf(false) }
    var purchaseHint by rememberSaveable { mutableStateOf("") }
    var hintFocused by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var showError by rememberSaveable { mutableStateOf(false) }

    val recent = remember(hints) { PurchaseHintRules.recent(hints) }
    val parsedAmount = remember(amount) { AmountCalculator.parse(amount) }
    val suggestions = remember(hints, purchaseHint) {
        PurchaseHintRules.suggest(hints, purchaseHint)
    }
    val resultsRequester = remember { BringIntoViewRequester() }
    val showRecent = purchaseHint.isBlank() && recent.isNotEmpty()
    val showSuggestions = hintFocused && suggestions.isNotEmpty()
    LaunchedEffect(hintFocused, purchaseHint, hints) {
        if (hintFocused && (showRecent || showSuggestions)) {
            // Подсказки должны быть видны над клавиатурой: прокручиваем
            // карточку так, чтобы блок подсказок попал в видимую область.
            delay(120)
            resultsRequester.bringIntoView()
        }
    }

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
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BasicTextField(
                value = amount,
                onValueChange = { input ->
                    amount = AmountCalculator.sanitizeInput(input)
                    showError = false
                },
                singleLine = true,
                textStyle = MaterialTheme.typography.displayLarge.copy(
                    color = MaterialTheme.colorScheme.onSurface,
                ),
                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                modifier = Modifier.weight(1f),
                decorationBox = { innerTextField ->
                    Box {
                        if (amount.isEmpty()) {
                            Text(
                                text = "Сумма",
                                style = MaterialTheme.typography.headlineMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.45f),
                            )
                        }
                        innerTextField()
                    }
                },
            )
            IconButton(onClick = { showCalculator = true }) {
                Icon(
                    imageVector = FinanceIcons.Calculator,
                    contentDescription = "Открыть калькулятор",
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        if (AmountCalculator.hasOperators(amount)) {
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = parsedAmount?.let { "= ${formatMoney(it, "RUB")}" } ?: "Проверьте выражение",
                style = MaterialTheme.typography.titleMedium,
                color = if (parsedAmount != null) {
                    MaterialTheme.colorScheme.primary
                } else {
                    MaterialTheme.colorScheme.error
                },
            )
        }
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

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = "Что за покупка?",
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                text = "необязательно",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
            )
        }
        Spacer(modifier = Modifier.height(6.dp))
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(48.dp)
                .clip(RoundedCornerShape(14.dp))
                .background(MaterialTheme.colorScheme.surface)
                .border(
                    width = 1.5.dp,
                    color = if (hintFocused) {
                        MaterialTheme.colorScheme.primary
                    } else {
                        MaterialTheme.colorScheme.outlineVariant
                    },
                    shape = RoundedCornerShape(14.dp),
                )
                .padding(horizontal = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            BasicTextField(
                value = purchaseHint,
                onValueChange = { input ->
                    purchaseHint = input.take(PurchaseHintRules.MAX_LENGTH)
                    showError = false
                },
                singleLine = true,
                textStyle = MaterialTheme.typography.bodyLarge.copy(
                    color = MaterialTheme.colorScheme.onSurface,
                ),
                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                modifier = Modifier
                    .weight(1f)
                    .onFocusChanged { hintFocused = it.isFocused },
                decorationBox = { innerTextField ->
                    Box {
                        if (purchaseHint.isEmpty()) {
                            Text(
                                text = "Например, Продукты или Закуски",
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
                            )
                        }
                        innerTextField()
                    }
                },
            )
            if (purchaseHint.isNotEmpty()) {
                Box(
                    modifier = Modifier
                        .size(22.dp)
                        .clip(CircleShape)
                        .background(MaterialTheme.colorScheme.surfaceVariant)
                        .clickable { purchaseHint = "" },
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = FinanceIcons.Close,
                        contentDescription = "Очистить",
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(13.dp),
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(6.dp))
        Text(
            text = when {
                purchaseHint.isBlank() -> "Начните вводить — подскажем из прошлых вводов"
                suggestions.isEmpty() -> "Нет совпадений — сохраним как новое после добавления"
                else -> "Нет нужного? Просто допишите — сохраним как новое"
            },
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.75f),
        )

        if (showRecent || showSuggestions) {
            Column(modifier = Modifier.bringIntoViewRequester(resultsRequester)) {
                if (showRecent) {
                    Spacer(modifier = Modifier.height(10.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "Недавние",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    text = "нажмите, чтобы подставить",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.6f),
                )
            }
            Spacer(modifier = Modifier.height(6.dp))
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                recent.forEach { hint ->
                    Row(
                        modifier = Modifier
                            .clip(RoundedCornerShape(999.dp))
                            .background(MaterialTheme.colorScheme.surfaceVariant)
                            .border(
                                width = 1.dp,
                                color = MaterialTheme.colorScheme.outlineVariant,
                                shape = RoundedCornerShape(999.dp),
                            )
                            .clickable {
                                purchaseHint = hint.text
                                hintFocused = false
                                focusManager.clearFocus()
                            }
                            .padding(horizontal = 11.dp, vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(5.dp),
                    ) {
                        Box(
                            modifier = Modifier
                                .size(5.dp)
                                .clip(CircleShape)
                                .background(MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.55f)),
                        )
                        Text(
                            text = hint.text,
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
                } else {
                    Spacer(modifier = Modifier.height(8.dp))
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(MaterialTheme.colorScheme.surface)
                    .border(
                        width = 1.dp,
                        color = MaterialTheme.colorScheme.outlineVariant,
                        shape = RoundedCornerShape(14.dp),
                    ),
            ) {
                suggestions.forEachIndexed { index, hint ->
                    if (index > 0) {
                        HorizontalDivider(
                            color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.6f),
                        )
                    }
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                purchaseHint = hint.text
                                hintFocused = false
                                focusManager.clearFocus()
                            }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = hint.text,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.weight(1f),
                        )
                        Text(
                            text = hintMeta(hint),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
            }
        }

        Spacer(modifier = Modifier.height(12.dp))
        SoftButton(
            text = if (saving) "Добавляю…" else "Добавить в очередь",
            enabled = !saving,
            onClick = {
                val value = AmountCalculator.parse(amount)
                if (value != null && value > 0.0) {
                    saving = true
                    showError = false
                    scope.launch {
                        val ok = onAdd(value, purchaseHint.takeIf { it.isNotBlank() })
                        saving = false
                        if (ok) {
                            amount = ""
                            purchaseHint = ""
                            hintFocused = false
                            focusManager.clearFocus()
                        }
                    }
                } else {
                    showError = true
                }
            },
            modifier = Modifier.fillMaxWidth(),
        )
        if (showCalculator) {
            CalculatorDialog(
                value = amount,
                onDismiss = { showCalculator = false },
                onApply = {
                    amount = it
                    showError = false
                    showCalculator = false
                },
            )
        }
    }
}

private fun hintMeta(hint: PurchaseHint): String {
    val ageMs = System.currentTimeMillis() - hint.lastUsedAt
    return when {
        hint.useCount <= 1 -> "1 раз"
        ageMs in 0..86_400_000 -> "недавно"
        else -> "${hint.useCount} раз"
    }
}
