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
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.finance.capture.data.CaptureDatabase
import com.finance.capture.data.ExpenseQueueRepository
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val repository = ExpenseQueueRepository(
            CaptureDatabase.get(this).pendingExpenseDao()
        )
        setContent {
            MaterialTheme {
                Surface(modifier = Modifier.fillMaxSize()) {
                    CaptureHome(repository)
                }
            }
        }
    }
}

/**
 * Каркас экрана захвата (Спринт 3): ручная позиция пишется в Room-очередь.
 * Далее: CameraX-скан, WorkManager upload, pairing QR.
 */
@Composable
fun CaptureHome(repository: ExpenseQueueRepository) {
    val scope = rememberCoroutineScope()
    var amount by remember { mutableStateOf("") }
    var pending by remember { mutableIntStateOf(0) }

    LaunchedEffect(Unit) {
        pending = repository.pendingCount()
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Text("Finance — захват расходов", style = MaterialTheme.typography.headlineSmall)

        OutlinedTextField(
            value = amount,
            onValueChange = { amount = it.filter { ch -> ch.isDigit() || ch == '.' || ch == ',' } },
            label = { Text("Сумма") },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
            singleLine = true,
            modifier = Modifier.fillMaxWidth()
        )

        Button(
            onClick = {
                val value = amount.replace(',', '.').toDoubleOrNull()
                if (value != null && value > 0.0) {
                    scope.launch {
                        repository.addManualExpense(value)
                        amount = ""
                        pending = repository.pendingCount()
                    }
                }
            }
        ) {
            Text("Добавить в очередь")
        }

        Text("В офлайн-очереди: $pending", style = MaterialTheme.typography.bodyLarge)
        Text(
            "Room-очередь готова; далее CameraX / WorkManager upload / pairing",
            style = MaterialTheme.typography.bodySmall
        )
    }
}
