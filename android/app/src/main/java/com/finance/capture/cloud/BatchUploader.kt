package com.finance.capture.cloud

import com.finance.capture.data.PendingExpense
import com.finance.capture.data.PendingExpenseDao
import com.finance.capture.data.PendingPhoto
import com.finance.capture.data.PendingPhotoDao
import com.finance.capture.data.NoteDao
import com.finance.capture.data.NoteSendEntity
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest
import java.time.Instant
import java.util.UUID

/** Файл батча к отправке. */
data class UploadFile(
    val name: String,
    val bytes: ByteArray,
    val mime: String,
    val type: String,
)

sealed interface UploadResult {
    data object NothingToUpload : UploadResult
    data class Uploaded(val batchId: String, val files: Int) : UploadResult
}

/**
 * Сборка и отправка батча inbox (AI_SPEC §8.1–8.2): сначала файлы, затем manifest.json;
 * после успешной отправки строки очереди помечаются `uploaded` с batch_id.
 * Повторный запуск переиспользует уже назначенный batch_id (retry не плодит батчи).
 */
class BatchUploader(
    private val expenseDao: PendingExpenseDao,
    private val photoDao: PendingPhotoDao,
    private val client: CloudClient,
    private val settings: CloudSettings,
    private val appVersion: String,
    private val noteDao: NoteDao? = null,
) {

    suspend fun uploadPending(
        onProgress: suspend (done: Int, total: Int) -> Unit = { _, _ -> },
    ): UploadResult {
        val expenses = expenseDao.pending()
        val photos = photoDao.pending()
        val noteSends = noteDao?.pendingSends().orEmpty()
        val existingPhotos = photos.filter { File(it.filePath).exists() }
        val missingPhotos = photos.filterNot { File(it.filePath).exists() }

        // Фото с пропавшим файлом отправить нельзя — помечаем failed, чтобы не висели pending.
        if (missingPhotos.isNotEmpty()) {
            photoDao.markStatus(missingPhotos.map { it.id }, PendingPhoto.STATUS_FAILED, null)
        }

        if (expenses.isEmpty() && existingPhotos.isEmpty() && noteSends.isEmpty()) {
            return UploadResult.NothingToUpload
        }

        // Retry переиспользует назначенный batch_id; новый — только если его ещё нет.
        val knownBatchIds = (expenses.mapNotNull { it.batchId } +
            existingPhotos.mapNotNull { it.batchId } +
            noteSends.mapNotNull { it.batchId }).distinct()
        val batchId = knownBatchIds.singleOrNull() ?: UUID.randomUUID().toString()

        expenseDao.assignPendingBatch(batchId)
        if (existingPhotos.isNotEmpty()) photoDao.assignPendingBatch(batchId)
        if (noteSends.isNotEmpty() && noteDao != null) {
            noteDao.assignSendBatch(noteSends.map { it.id }, batchId)
        }
        val noteItemsBySend: Map<String, List<com.finance.capture.data.NoteItemEntity>> =
            if (noteSends.isNotEmpty() && noteDao != null) {
                noteSends.associate { send ->
                    send.id to if (send.kind == NoteSendEntity.KIND_PURCHASE) {
                        noteDao.itemsForSend(send.id)
                    } else {
                        emptyList()
                    }
                }
            } else {
                emptyMap()
            }

        val files = buildList {
            existingPhotos.forEachIndexed { index, photo ->
                val file = File(photo.filePath)
                add(
                    UploadFile(
                        name = "img_%03d.jpg".format(index + 1),
                        bytes = file.readBytes(),
                        mime = PendingPhoto.MIME_JPEG,
                        type = "photo",
                    )
                )
            }
            val jsonl = expenses.joinToString(separator = "\n") { expenseJson(it) }
            add(
                UploadFile(
                    name = EXPENSES_FILE,
                    bytes = jsonl.toByteArray(Charsets.UTF_8),
                    mime = "application/jsonl",
                    type = "expense",
                )
            )
            if (noteSends.isNotEmpty() && noteDao != null) {
                add(
                    UploadFile(
                        name = NoteUploadFormat.FILE_NAME,
                        bytes = NoteUploadFormat
                            .jsonl(noteSends, noteItemsBySend)
                            .toByteArray(Charsets.UTF_8),
                        mime = "application/jsonl",
                        type = "note",
                    )
                )
            }
        }

        val batchPath = "$CLOUD_ROOT/inbox/${settings.deviceId}/$batchId"
        client.mkdir(batchPath)
        val total = files.size + 1 // файлы + manifest
        onProgress(0, total)
        files.forEachIndexed { index, file ->
            client.put("$batchPath/${file.name}", file.bytes)
            onProgress(index + 1, total)
        }
        // Manifest — последним: PC читает только батчи с валидным манифестом.
        client.put("$batchPath/$MANIFEST_FILE", manifestJson(batchId, files).toByteArray(Charsets.UTF_8))
        onProgress(total, total)

        expenseDao.markStatus(expenses.map { it.clientTxId }, PendingExpense.STATUS_UPLOADED, batchId)
        photoDao.markStatus(existingPhotos.map { it.id }, PendingPhoto.STATUS_UPLOADED, batchId)
        if (noteSends.isNotEmpty() && noteDao != null) {
            noteDao.markSendStatus(
                noteSends.map { it.id },
                NoteSendEntity.STATUS_UPLOADED,
                batchId,
            )
        }
        return UploadResult.Uploaded(batchId, files.size)
    }

    private fun expenseJson(expense: PendingExpense): String = JSONObject().apply {
        put("schema_version", 1)
        put("client_tx_id", expense.clientTxId)
        put("member_id", expense.memberId)
        put("device_id", expense.deviceId)
        put("type", expense.type)
        put("amount", expense.amount)
        put("currency", expense.currency)
        put("date", expense.date)
        expense.categoryHint?.let { put("category_hint", it) }
        expense.payeeHint?.let { put("payee_hint", it) }
        expense.comment?.let { put("comment", it) }
        put("created_at", expense.createdAt)
    }.toString()

    private fun manifestJson(batchId: String, files: List<UploadFile>): String = JSONObject().apply {
        put("schema_version", 1)
        put("batch_id", batchId)
        put("device_id", settings.deviceId)
        put("member_id", settings.memberId)
        put("created_at", Instant.now().toString())
        put("app_version", appVersion)
        put("items", JSONArray().apply {
            files.forEach { file ->
                put(JSONObject().apply {
                    put("type", file.type)
                    put("file", file.name)
                    put("sha256", sha256(file.bytes))
                    put("size", file.bytes.size)
                    // §7.1: mime указан для photo; для expense он не требуется.
                    if (file.type != "expense") put("mime", file.mime)
                })
            }
        })
    }.toString()

    private fun sha256(bytes: ByteArray): String =
        MessageDigest.getInstance("SHA-256").digest(bytes)
            .joinToString("") { b -> "%02x".format(b.toInt() and 0xFF) }

    companion object {
        const val CLOUD_ROOT = "home-finance"
        const val MANIFEST_FILE = "manifest.json"
        const val EXPENSES_FILE = "expenses.jsonl"
    }
}
