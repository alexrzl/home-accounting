package com.finance.capture.media

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import java.io.File
import kotlin.math.max

/**
 * Локальное сжатие фото чека (FR-AND-01): downscale до [maxDim] по длинной стороне
 * и повторное кодирование JPEG [quality]. Если сжатый файл не меньше исходного —
 * исходник сохраняется как есть.
 */
object ReceiptCompressor {

    fun compress(file: File, maxDim: Int = 2000, quality: Int = 85): File {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.absolutePath, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return file

        var sample = 1
        while (max(bounds.outWidth, bounds.outHeight) / sample > maxDim) {
            sample *= 2
        }

        val options = BitmapFactory.Options().apply { inSampleSize = sample }
        val bitmap = BitmapFactory.decodeFile(file.absolutePath, options) ?: return file

        val compressed = File(file.parentFile, file.name + ".compressed")
        compressed.outputStream().use { out ->
            bitmap.compress(Bitmap.CompressFormat.JPEG, quality, out)
        }
        bitmap.recycle()

        if (compressed.length() in 1 until file.length()) {
            compressed.copyTo(file, overwrite = true)
        }
        compressed.delete()
        return file
    }
}
