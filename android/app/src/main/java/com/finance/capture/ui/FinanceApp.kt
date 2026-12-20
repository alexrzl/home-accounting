package com.finance.capture.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.work.WorkInfo
import androidx.work.WorkManager
import com.finance.capture.cloud.BatchCard
import com.finance.capture.cloud.CloudSettings
import com.finance.capture.cloud.CloudSettingsStore
import com.finance.capture.cloud.StatusRepository
import com.finance.capture.cloud.UploadScheduler
import com.finance.capture.cloud.UploadWorker
import com.finance.capture.data.CaptureDatabase
import com.finance.capture.data.ExpenseQueueRepository
import com.finance.capture.data.NoteRepository
import com.finance.capture.data.PurchaseHint
import com.finance.capture.data.ReceiptRepository
import com.finance.capture.media.ReceiptImporter
import com.finance.capture.ui.icons.FinanceIcons
import com.finance.capture.ui.screens.CaptureScreen
import com.finance.capture.ui.screens.MoreScreen
import com.finance.capture.ui.screens.NotesScreen
import com.finance.capture.ui.screens.ReceiptDetailScreen
import com.finance.capture.ui.screens.ReceiptsScreen
import com.finance.capture.ui.screens.SyncScreen
import com.finance.capture.ui.theme.FinanceTheme
import com.finance.capture.ui.theme.ThemeMode
import com.finance.capture.ui.theme.ThemePreferences
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale

private enum class Tab(val label: String) {
    Capture("Захват"),
    Receipts("Чеки"),
    Notes("Заметки"),
    Sync("Синк"),
    More("Ещё"),
}

private sealed interface Overlay {
    data object Camera : Overlay
    data object Pairing : Overlay
    data class Detail(val batch: BatchCard) : Overlay
}

/**
 * Корень редизайна: тема, 4 вкладки, FAB и полноэкранные оверлеи (камера, QR, деталь).
 * Настройки пересоздают репозитории: после pair-а меняется облако (provider/url/token/ключ),
 * поэтому статусы и загрузка должны смотреть на новые CloudSettings.
 */
@Composable
fun FinanceRoot(database: CaptureDatabase) {
    val context = LocalContext.current
    val themePreferences = remember { ThemePreferences(context) }
    var themeMode by remember { mutableStateOf(themePreferences.load()) }
    var settingsEpoch by rememberSaveable { mutableStateOf(0) }

    val settings = remember(settingsEpoch) { CloudSettingsStore(context).load() }
    val expenseRepository = remember(settingsEpoch) {
        ExpenseQueueRepository(
            dao = database.pendingExpenseDao(),
            purchaseHintDao = database.purchaseHintDao(),
            memberId = settings.memberId,
            deviceId = settings.deviceId,
        )
    }
    val receiptRepository = remember(settingsEpoch) {
        ReceiptRepository(database.pendingPhotoDao())
    }
    val noteRepository = remember(settingsEpoch) { NoteRepository(database) }
    val statusRepository = remember(settingsEpoch) {
        runCatching { StatusRepository.create(context, settings, database) }.getOrNull()
    }

    FinanceTheme(themeMode = themeMode) {
        FinanceApp(
            settings = settings,
            expenseRepository = expenseRepository,
            receiptRepository = receiptRepository,
            noteRepository = noteRepository,
            statusRepository = statusRepository,
            themeMode = themeMode,
            onThemeModeChange = { mode ->
                themePreferences.save(mode)
                themeMode = mode
            },
            onPaired = { settingsEpoch += 1 },
        )
    }
}

@Composable
private fun FinanceApp(
    settings: CloudSettings,
    expenseRepository: ExpenseQueueRepository,
    receiptRepository: ReceiptRepository,
    noteRepository: NoteRepository,
    statusRepository: StatusRepository?,
    themeMode: ThemeMode,
    onThemeModeChange: (ThemeMode) -> Unit,
    onPaired: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }

    var tab by rememberSaveable { mutableStateOf(Tab.Capture) }
    var overlay by remember { mutableStateOf<Overlay?>(null) }
    var pendingExpenses by remember { mutableIntStateOf(0) }
    var pendingPhotos by remember { mutableIntStateOf(0) }
    var totalExpenses by remember { mutableIntStateOf(0) }
    var totalPhotos by remember { mutableIntStateOf(0) }
    var pendingNotes by remember { mutableIntStateOf(0) }
    var workState by remember { mutableStateOf<WorkInfo.State?>(null) }
    var progressDone by remember { mutableIntStateOf(-1) }
    var progressTotal by remember { mutableIntStateOf(0) }
    var purchaseHints by remember { mutableStateOf<List<PurchaseHint>>(emptyList()) }

    fun notify(message: String) {
        scope.launch { snackbarHostState.showSnackbar(message) }
    }

    suspend fun refreshCounts() {
        pendingExpenses = expenseRepository.pendingCount()
        pendingPhotos = receiptRepository.photoCount()
        totalExpenses = expenseRepository.totalCount()
        totalPhotos = receiptRepository.totalPhotoCount()
        pendingNotes = noteRepository.pendingUploadCount()
        purchaseHints = expenseRepository.purchaseHints()
    }

    LaunchedEffect(expenseRepository, receiptRepository) {
        refreshCounts()
    }

    LaunchedEffect(expenseRepository, receiptRepository) {
        WorkManager.getInstance(context)
            .getWorkInfosForUniqueWorkFlow(UploadScheduler.WORK_NAME)
            .collect { infos ->
                val info = infos.lastOrNull()
                workState = info?.state
                progressDone = info?.progress?.getInt(UploadWorker.PROGRESS_DONE, -1) ?: -1
                progressTotal = info?.progress?.getInt(UploadWorker.PROGRESS_TOTAL, 0) ?: 0
                refreshCounts()
            }
    }

    val scanPages = rememberDocumentScanLauncher(
        onScanned = { uris ->
            scope.launch {
                val files = withContext(Dispatchers.IO) {
                    uris.mapNotNull { uri ->
                        runCatching { ReceiptImporter.importPage(context, uri) }.getOrNull()
                    }
                }
                files.forEach { receiptRepository.addCapturedReceipt(it) }
                refreshCounts()
                if (files.isNotEmpty()) UploadScheduler.schedule(context)
                notify(
                    if (files.size == uris.size) {
                        "Отсканировано страниц: ${files.size}"
                    } else {
                        "Импортировано ${files.size} из ${uris.size} страниц"
                    },
                )
            }
        },
        onError = { notify(it) },
    )

    BackHandler(enabled = overlay != null) {
        overlay = null
    }
    BackHandler(enabled = overlay == null && tab != Tab.Capture) {
        tab = Tab.Capture
    }

    when (val current = overlay) {
        Overlay.Camera -> {
            CameraGate(
                onCaptured = { file ->
                    scope.launch {
                        receiptRepository.addCapturedReceipt(file)
                        refreshCounts()
                        UploadScheduler.schedule(context)
                        overlay = null
                        notify("Чек добавлен в очередь")
                    }
                },
                onClose = { overlay = null },
            )
            return
        }

        Overlay.Pairing -> {
            QrPairingGate(
                onPaired = { payload ->
                    val store = CloudSettingsStore(context)
                    store.save(payload.toSettings(store.load()))
                    overlay = null
                    onPaired()
                    notify("Пара сохранена — облако подключено")
                },
                onClose = { overlay = null },
            )
            return
        }

        is Overlay.Detail -> {
            ReceiptDetailScreen(
                batch = current.batch,
                repository = statusRepository,
                onBack = { overlay = null },
            )
            return
        }

        null -> Unit
    }

    Scaffold(
        containerColor = MaterialTheme.colorScheme.background,
        snackbarHost = { SnackbarHost(hostState = snackbarHostState) },
        bottomBar = {
            FinanceBottomBar(
                current = tab,
                badge = pendingExpenses + pendingPhotos + pendingNotes,
                onSelect = { tab = it },
            )
        },
        floatingActionButton = {
            if (tab == Tab.Receipts) {
                FloatingActionButton(
                    onClick = { overlay = Overlay.Camera },
                    containerColor = MaterialTheme.colorScheme.primary,
                    contentColor = MaterialTheme.colorScheme.onPrimary,
                    shape = CircleShape,
                ) {
                    Icon(
                        imageVector = FinanceIcons.Camera,
                        contentDescription = "Сканировать чек",
                        modifier = Modifier.size(24.dp),
                    )
                }
            }
        },
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            when (tab) {
                Tab.Capture -> CaptureScreen(
                    pendingCount = pendingExpenses + pendingPhotos,
                    workState = workState,
                    hintHistory = purchaseHints,
                    onPhotoCaptured = { file ->
                        scope.launch {
                            receiptRepository.addCapturedReceipt(file)
                            refreshCounts()
                            UploadScheduler.schedule(context)
                            notify("Фото добавлено в очередь · камера выключена")
                        }
                    },
                    onOpenFullScreen = { overlay = Overlay.Camera },
                    onScanMulti = scanPages,
                    onManualAdd = { amount, purchaseHint ->
                        runCatching {
                            expenseRepository.addManualExpense(
                                amount = amount,
                                purchaseHint = purchaseHint,
                            )
                        }
                            .onSuccess {
                                refreshCounts()
                                UploadScheduler.schedule(context)
                                val suffix = purchaseHint
                                    ?.trim()
                                    ?.takeIf { it.isNotEmpty() }
                                    ?.let { " · $it" }
                                    .orEmpty()
                                notify("Добавлено: ${formatAmount(amount)} ₽$suffix")
                            }
                            .onFailure { notify("Не удалось добавить: ${it.message}") }
                            .isSuccess
                    },
                )

                Tab.Receipts -> ReceiptsScreen(
                    repository = statusRepository,
                    onScan = { overlay = Overlay.Camera },
                    onOpenDetail = { overlay = Overlay.Detail(it) },
                    noteRepository = noteRepository,
                )

                Tab.Notes -> NotesScreen(
                    repository = noteRepository,
                    onUploadNeeded = {
                        UploadScheduler.schedule(context)
                        scope.launch { refreshCounts() }
                    },
                    onMessage = { notify(it) },
                )

                Tab.Sync -> SyncScreen(
                    pendingExpenses = pendingExpenses,
                    pendingPhotos = pendingPhotos,
                    pendingNotes = pendingNotes,
                    workState = workState,
                    progressDone = progressDone,
                    progressTotal = progressTotal,
                    paired = settings.familyKeyB64 != null,
                    provider = settings.provider,
                    onSend = {
                        UploadScheduler.schedule(context)
                        notify("Отправка запущена")
                    },
                    onScanQr = { overlay = Overlay.Pairing },
                )

                Tab.More -> MoreScreen(
                    themeMode = themeMode,
                    onThemeModeChange = onThemeModeChange,
                    totalExpenses = totalExpenses,
                    totalPhotos = totalPhotos,
                    provider = settings.provider,
                    encrypted = settings.encrypt || settings.familyKeyB64 != null,
                    memberId = settings.memberId,
                )
            }
        }
    }
}

@Composable
private fun FinanceBottomBar(
    current: Tab,
    badge: Int,
    onSelect: (Tab) -> Unit,
) {
    Surface(
        modifier = Modifier.navigationBarsPadding(),
        color = MaterialTheme.colorScheme.surface,
    ) {
        Column {
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(84.dp)
                    .padding(top = 8.dp),
                verticalAlignment = Alignment.Top,
            ) {
                Tab.entries.forEach { tab ->
                    val selected = tab == current
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .selectable(
                                selected = selected,
                                role = Role.Tab,
                                onClick = { onSelect(tab) },
                            )
                            .padding(top = 4.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        Box {
                            Icon(
                                imageVector = tabIcon(tab),
                                contentDescription = tab.label,
                                tint = if (selected) {
                                    MaterialTheme.colorScheme.primary
                                } else {
                                    MaterialTheme.colorScheme.onSurfaceVariant
                                },
                                modifier = Modifier.size(24.dp),
                            )
                            if (tab == Tab.Sync && badge > 0) {
                                Box(
                                    modifier = Modifier
                                        .align(Alignment.TopEnd)
                                        .offset(x = 10.dp, y = (-4).dp)
                                        .clip(CircleShape)
                                        .background(MaterialTheme.colorScheme.primary)
                                        .padding(horizontal = 4.dp, vertical = 1.dp),
                                ) {
                                    Text(
                                        text = if (badge > 99) "99+" else badge.toString(),
                                        style = MaterialTheme.typography.labelSmall,
                                        fontSize = 9.sp,
                                        color = MaterialTheme.colorScheme.onPrimary,
                                        textAlign = TextAlign.Center,
                                    )
                                }
                            }
                        }
                        Text(
                            text = tab.label,
                            style = MaterialTheme.typography.labelSmall,
                            color = if (selected) {
                                MaterialTheme.colorScheme.primary
                            } else {
                                MaterialTheme.colorScheme.onSurfaceVariant
                            },
                        )
                    }
                }
            }
        }
    }
}

private fun tabIcon(tab: Tab) = when (tab) {
    Tab.Capture -> FinanceIcons.Camera
    Tab.Receipts -> FinanceIcons.Receipt
    Tab.Notes -> FinanceIcons.Note
    Tab.Sync -> FinanceIcons.Cloud
    Tab.More -> FinanceIcons.Menu
}

private fun formatAmount(amount: Double): String =
    java.text.NumberFormat.getNumberInstance(Locale.forLanguageTag("ru")).apply {
        maximumFractionDigits = 2
    }.format(amount)
