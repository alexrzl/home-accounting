package com.finance.capture.ui

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.Button
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import com.google.mlkit.vision.documentscanner.GmsDocumentScannerOptions
import com.google.mlkit.vision.documentscanner.GmsDocumentScanning
import com.google.mlkit.vision.documentscanner.GmsDocumentScanningResult

/**
 * ML Kit Document Scanner (Спринт 3, FR-AND-01): авто-обрезка/перспектива + многостраничный захват.
 * Возвращает content-URI страниц; импорт в Room-очередь выполняет вызывающая сторона.
 */
@Composable
fun DocumentScanButton(
    onScanned: (List<Uri>) -> Unit,
    onError: (String) -> Unit,
) {
    val context = LocalContext.current
    val launcher = rememberLauncherForActivityResult(
        ActivityResultContracts.StartIntentSenderForResult()
    ) { result ->
        if (result.resultCode != Activity.RESULT_OK) {
            onError("Сканирование отменено")
            return@rememberLauncherForActivityResult
        }
        val scanResult = result.data?.let { data ->
            runCatching { GmsDocumentScanningResult.fromActivityResultIntent(data) }.getOrNull()
        }
        val pages = scanResult?.pages?.map { it.imageUri }.orEmpty()
        if (pages.isEmpty()) {
            onError("Страницы не получены")
        } else {
            onScanned(pages)
        }
    }

    Button(onClick = {
        val activity = context.findActivity()
        if (activity == null) {
            onError("Нет Activity для запуска сканера")
            return@Button
        }
        val options = GmsDocumentScannerOptions.Builder()
            .setGalleryImportAllowed(false)
            .setPageLimit(10)
            .setResultFormats(GmsDocumentScannerOptions.RESULT_FORMAT_JPEG)
            .setScannerMode(GmsDocumentScannerOptions.SCANNER_MODE_FULL)
            .build()

        GmsDocumentScanning.getClient(options)
            .getStartScanIntent(activity)
            .addOnSuccessListener { intentSender ->
                launcher.launch(IntentSenderRequest.Builder(intentSender).build())
            }
            .addOnFailureListener { exception ->
                onError(exception.message ?: "Не удалось запустить сканер")
            }
    }) {
        Text("Сканировать чек (авто, многостр.)")
    }
}

private fun Context.findActivity(): Activity? {
    var current: Context = this
    while (current is ContextWrapper) {
        if (current is Activity) return current
        current = current.baseContext
    }
    return null
}
