package com.finance.capture

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.work.WorkManager
import com.finance.capture.cloud.CloudSettingsStore
import com.finance.capture.cloud.StatusRepository
import com.finance.capture.cloud.UploadScheduler
import com.finance.capture.data.CaptureDatabase
import com.finance.capture.data.ExpenseQueueRepository
import com.finance.capture.data.ReceiptRepository
import com.finance.capture.media.ReceiptImporter
import com.finance.capture.ui.CameraGate
import com.finance.capture.ui.DocumentScanButton
import com.finance.capture.ui.HistoryScreen
import com.finance.capture.ui.QrPairingGate
import com.finance.capture.ui.UpdateCheckButton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

private enum class Screen { Home, Camera, Pairing, History }

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val database = CaptureDatabase.get(this)
        val cloudSettings = CloudSettingsStore(this).load()
        val expenseRepository = ExpenseQueueRepository(
            dao = database.pendingExpenseDao(),
            memberId = cloudSettings.memberId,
            deviceId = cloudSettings.deviceId,
        )
        val receiptRepository = ReceiptRepository(database.pendingPhotoDao())
        // Без облака/ключа E2E экран истории недоступен, но приложение должно
        // запускаться (не падать в onCreate).
        val statusRepository = runCatching {
            StatusRepository.create(this, cloudSettings, database)
        }.getOrNull()

        setContent {
            MaterialTheme {
                Surface(modifier = Modifier.fillMaxSize()) {
                    AppRoot(expenseRepository, receiptRepository, statusRepository)
                }
            }
        }
    }
}

@Composable
fun AppRoot(
    expenseRepository: ExpenseQueueRepository,
    receiptRepository: ReceiptRepository,
    statusRepository: StatusRepository?,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var screen by remember { mutableStateOf(Screen.Home) }
    var amount by remember { mutableStateOf("") }
    var pendingExpenses by remember { mutableIntStateOf(0) }
    var pendingPhotos by remember { mutableIntStateOf(0) }
    var status by remember { mutableStateOf<String?>(null) }

    suspend fun refreshCounts() {
        pendingExpenses = expenseRepository.pendingCount()
        pendingPhotos = receiptRepository.photoCount()
    }

    LaunchedEffect(Unit) {
        WorkManager.getInstance(context)
            .getWorkInfosForUniqueWorkFlow(UploadScheduler.WORK_NAME)
            .collect { refreshCounts() }
    }

    when (screen) {
        Screen.Home -> Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text("Finance — захват расходов", style = MaterialTheme.typography.headlineSmall)

            OutlinedTextField(
                value = amount,
                onValueChange = { amount = it.filter { ch -> ch.isDigit() || ch == '.' || ch == ',' } },
                label = { Text("Сумма") },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )

            Button(
                onClick = {
                    val value = amount.replace(',', '.').toDoubleOrNull()
                    if (value != null && value > 0.0) {
                        scope.launch {
                            expenseRepository.addManualExpense(value)
                            amount = ""
                            refreshCounts()
                            UploadScheduler.schedule(context)
                        }
                    }
                },
            ) {
                Text("Добавить в очередь")
            }

            Button(onClick = { screen = Screen.Camera }) {
                Text("Сканировать чек (камера)")
            }

            DocumentScanButton(
                onScanned = { uris ->
                    scope.launch {
                        val files = withContext(Dispatchers.IO) {
                            uris.mapNotNull { uri ->
                                runCatching { ReceiptImporter.importPage(context, uri) }.getOrNull()
                            }
                        }
                        files.forEach { receiptRepository.addCapturedReceipt(it) }
                        refreshCounts()
                        UploadScheduler.schedule(context)
                        status = if (files.size == uris.size) {
                            "Отсканировано страниц: ${files.size}"
                        } else {
                            "Импортировано ${files.size} из ${uris.size} страниц (ошибки чтения)"
                        }
                    }
                },
                onError = { message -> status = message },
            )

            Button(onClick = { UploadScheduler.schedule(context) }) {
                Text("Отправить в облако")
            }

            Button(onClick = { screen = Screen.History }, enabled = statusRepository != null) {
                Text("Мои чеки")
            }

            UpdateCheckButton()

            Button(onClick = { screen = Screen.Pairing }) {
                Text("Спарить с ПК (QR)")
            }

            Text(
                "Офлайн-очередь: позиций $pendingExpenses, фото $pendingPhotos",
                style = MaterialTheme.typography.bodyLarge,
            )
            status?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
            Text(
                "Room-очередь + CameraX; далее WorkManager upload / pairing",
                style = MaterialTheme.typography.bodySmall,
            )
        }

        Screen.Camera -> CameraGate(
            onCaptured = { file ->
                scope.launch {
                    receiptRepository.addCapturedReceipt(file)
                    refreshCounts()
                    UploadScheduler.schedule(context)
                    screen = Screen.Home
                }
            },
            onClose = { screen = Screen.Home },
        )

        Screen.Pairing -> QrPairingGate(
            onPaired = { payload ->
                val store = CloudSettingsStore(context)
                store.save(payload.toSettings(store.load()))
                screen = Screen.Home
            },
            onClose = { screen = Screen.Home },
        )

        Screen.History -> {
            val repository = statusRepository
            if (repository == null) {
                Column {
                    Text("Облако не настроено — статусы недоступны")
                    Button(onClick = { screen = Screen.Home }) { Text("Назад") }
                }
            } else {
                HistoryScreen(
                    statusRepository = repository,
                    onBack = { screen = Screen.Home },
                )
            }
        }
    }
}
