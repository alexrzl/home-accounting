package com.finance.capture.cloud

import android.content.Context
import com.finance.capture.data.BatchStatusEntity
import com.finance.capture.data.BatchStatusDao
import com.finance.capture.data.BatchStatusParser
import com.finance.capture.data.CaptureDatabase
import com.finance.capture.data.ExpenseSummary
import com.finance.capture.data.ExpenseSummaryDao
import com.finance.capture.data.ExpenseSummaryEntity
import com.finance.capture.data.ExpenseSummaryParser
import com.finance.capture.data.PendingExpense
import com.finance.capture.data.PendingExpenseDao
import com.finance.capture.data.PendingPhoto
import com.finance.capture.data.PendingPhotoDao
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.map
import java.time.Instant

/** Строка экрана «Мои чеки»: батч + число файлов + статус (облачный или локальный). */
data class BatchCard(
    val batchId: String,
    val date: String,
    val fileCount: Int,
    val status: String,
    val error: String?,
    val total: Double? = null,
    val currency: String? = null,
    val categories: List<com.finance.capture.data.CategoryExpense> = emptyList(),
)

data class StatusRefreshResult(
    val updated: Int,
    val failed: Int,
    val errors: List<String>,
)

/**
 * Чтение outbox-статусов батчей (Спринт 7, FR-AND-04):
 * GET `<cloud root>/home-finance/outbox/status/<batchId>.json`, парсинг и Room-кэш.
 * Провайдер строится через [CloudClientFactory] (local/WebDAV + E2E через [EncryptedCloudClient]).
 */
class StatusRepository(
    private val expenseDao: PendingExpenseDao,
    private val photoDao: PendingPhotoDao,
    private val statusDao: BatchStatusDao,
    private val client: CloudClient,
    private val summaryDao: ExpenseSummaryDao? = null,
) {

    /**
     * Обновить кэш для всех батчей из очереди. Отсутствующий файл — не ошибка
     * (ещё нет решения на PC); сеть/ключ/парсинг попадают в [StatusRefreshResult.failed].
     */
    suspend fun refresh(): StatusRefreshResult {
        var updated = 0
        var failed = 0
        val errors = mutableListOf<String>()
        for (batchId in distinctBatchIds()) {
            val path = "$STATUS_ROOT/$batchId.json"
            val bytes = try {
                client.get(path)
            } catch (error: Exception) {
                failed++
                errors.add("$batchId: ${error.message ?: error::class.simpleName}")
                continue
            } ?: continue
            val status = try {
                BatchStatusParser.parse(bytes)
            } catch (error: Exception) {
                failed++
                errors.add("$batchId: ${error.message ?: "parse error"}")
                continue
            }
            statusDao.upsert(status.toEntity())
            updated++
        }
        // Сводка аддитивна: её ошибка не должна ломать обновление статусов.
        runCatching { refreshSummary() }
        return StatusRefreshResult(updated = updated, failed = failed, errors = errors)
    }

    /** Забрать `outbox/summary.json` и обновить кэш; `false`, если файла нет/битый. */
    suspend fun refreshSummary(): Boolean {
        val dao = summaryDao ?: return false
        val bytes = try {
            client.get(SUMMARY_PATH)
        } catch (_: Exception) {
            return false
        } ?: return false
        val json = try {
            String(bytes, Charsets.UTF_8)
        } catch (_: Exception) {
            return false
        }
        val parsed = runCatching { ExpenseSummaryParser.parse(json) }.getOrNull() ?: return false
        dao.upsert(
            ExpenseSummaryEntity(
                json = json,
                updatedAt = Instant.now().toString(),
            ),
        )
        return parsed.months.isNotEmpty() || parsed.baseCurrency.isNotBlank()
    }

    /** Последняя сводка из Room-кэша (null, если ещё не загружали). */
    fun observeSummary(): Flow<ExpenseSummary?> =
        summaryDao?.observe()?.map { entity ->
            entity?.let { row ->
                runCatching { ExpenseSummaryParser.parse(row.json) }.getOrNull()
            }
        } ?: flowOf(null)

    suspend fun distinctBatchIds(): List<String> =
        (expenseDao.distinctBatchIds() + photoDao.distinctBatchIds()).distinct()

    fun observeStatuses(): Flow<List<BatchStatusEntity>> = statusDao.observeAll()

    /** Список батчей для экрана: статусы из Room + локальные строки очереди. */
    fun observeBatches(): Flow<List<BatchCard>> = combine(
        statusDao.observeAll(),
        expenseDao.observeAll(),
        photoDao.observeAll(),
    ) { statuses, expenses, photos ->
        val statusByBatch = statuses.associateBy { it.batchId }
        val batches = linkedMapOf<String, BatchAccumulator>()

        fun add(batchId: String?, createdAt: String, localStatus: String) {
            if (batchId == null) return
            val acc = batches.getOrPut(batchId) { BatchAccumulator() }
            acc.fileCount += 1
            if (acc.date == null || createdAt < acc.date!!) acc.date = createdAt
            acc.localStatus = localStatus
        }

        expenses.forEach { add(it.batchId, it.createdAt, it.status) }
        photos.forEach { add(it.batchId, it.createdAt, it.status) }

        batches.map { (batchId, acc) ->
            val cloud = statusByBatch[batchId]
            BatchCard(
                batchId = batchId,
                date = cloud?.processedAt ?: acc.date.orEmpty(),
                fileCount = acc.fileCount,
                status = cloud?.status ?: acc.localStatus,
                error = cloud?.error,
                total = cloud?.total,
                currency = cloud?.currency,
                categories = BatchStatusParser.parseCategories(cloud?.categoriesJson),
            )
        }.sortedByDescending { it.date }
    }

    private class BatchAccumulator {
        var fileCount: Int = 0
        var date: String? = null
        var localStatus: String = PendingExpense.STATUS_PENDING
    }

    companion object {
        const val STATUS_ROOT = "${BatchUploader.CLOUD_ROOT}/outbox/status"
        const val SUMMARY_PATH = "${BatchUploader.CLOUD_ROOT}/outbox/summary.json"

        fun create(context: Context, settings: CloudSettings, db: CaptureDatabase): StatusRepository =
            StatusRepository(
                expenseDao = db.pendingExpenseDao(),
                photoDao = db.pendingPhotoDao(),
                statusDao = db.batchStatusDao(),
                client = CloudClientFactory.create(context, settings),
                summaryDao = db.expenseSummaryDao(),
            )
    }
}
