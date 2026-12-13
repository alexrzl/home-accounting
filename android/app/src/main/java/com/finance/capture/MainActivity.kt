package com.finance.capture

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import com.finance.capture.data.CaptureDatabase
import com.finance.capture.ui.FinanceRoot

/**
 * Единственная Activity: весь интерфейс — Compose (4 вкладки + FAB, макет
 * design/android-redesign). Репозитории создаются в [FinanceRoot], чтобы после
 * pairing-а пересобрать облако и memberId без перезапуска приложения.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val database = CaptureDatabase.get(this)
        setContent {
            FinanceRoot(database = database)
        }
    }
}
