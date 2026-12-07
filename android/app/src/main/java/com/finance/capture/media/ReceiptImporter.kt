package com.finance.capture.media

import android.content.Context
import android.net.Uri
import java.io.File
import java.util.UUID

/** Импорт страницы из ML Kit Document Scanner (content-URI) в app-private файл + сжатие. */
object ReceiptImporter {

    fun importPage(context: Context, uri: Uri): File {
        val directory = File(context.filesDir, "receipts").apply { mkdirs() }
        val file = File(directory, "receipt-${UUID.randomUUID()}.jpg")

        val input = context.contentResolver.openInputStream(uri)
            ?: error("не удалось открыть страницу: $uri")
        input.use { source ->
            file.outputStream().use { target -> source.copyTo(target) }
        }
        return ReceiptCompressor.compress(file)
    }
}
