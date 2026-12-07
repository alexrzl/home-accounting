package com.finance.capture.data

import android.graphics.BitmapFactory
import java.io.File
import java.security.MessageDigest
import java.time.Instant
import java.util.UUID

/**
 * Обёртка над Room-очередью фото чеков. Сжатие выполняется до вызова
 * ([com.finance.capture.media.ReceiptCompressor]); здесь — sha256/размеры и запись.
 */
class ReceiptRepository(private val dao: PendingPhotoDao) {

    suspend fun addCapturedReceipt(file: File): PendingPhoto {
        val bytes = file.readBytes()
        val sha256 = MessageDigest.getInstance("SHA-256")
            .digest(bytes)
            .joinToString("") { b -> "%02x".format(b.toInt() and 0xFF) }

        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.absolutePath, bounds)

        val photo = PendingPhoto(
            id = UUID.randomUUID().toString(),
            filePath = file.absolutePath,
            sha256 = sha256,
            sizeBytes = file.length(),
            width = bounds.outWidth.coerceAtLeast(0),
            height = bounds.outHeight.coerceAtLeast(0),
            createdAt = Instant.now().toString(),
        )
        dao.insert(photo)
        return photo
    }

    suspend fun photoCount(): Int = dao.countPending()

    suspend fun totalPhotoCount(): Int = dao.countAll()

    suspend fun pendingPhotos(): List<PendingPhoto> = dao.pending()
}
