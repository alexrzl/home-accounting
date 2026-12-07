package com.finance.capture.data

import androidx.room.Entity
import androidx.room.PrimaryKey

/**
 * Фото чека в офлайн-очереди (Спринт 3, FR-AND-01).
 * Соответствует элементу `manifest.json` типа `photo` (AI_SPEC §7.1):
 * file/sha256/size/mime; `status`/`batchId` — локальное состояние доставки.
 */
@Entity(tableName = "pending_photos")
data class PendingPhoto(
    @PrimaryKey val id: String,
    val filePath: String,
    val sha256: String,
    val sizeBytes: Long,
    val width: Int,
    val height: Int,
    val createdAt: String,
    val status: String = STATUS_PENDING,
    val batchId: String? = null,
) {
    companion object {
        const val STATUS_PENDING = "pending"
        const val STATUS_UPLOADED = "uploaded"
        const val STATUS_FAILED = "failed"
        const val MIME_JPEG = "image/jpeg"
    }
}
