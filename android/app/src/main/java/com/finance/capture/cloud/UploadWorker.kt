package com.finance.capture.cloud

import android.content.Context
import android.util.Log
import androidx.work.Data
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import com.finance.capture.data.CaptureDatabase

/**
 * WorkManager-воркер отправки офлайн-очереди (Спринт 3, FR-AND-03):
 * собирает батч, пишет файлы, manifest последним, помечает строки uploaded.
 * Транзиентные ошибки → Result.retry() с экспоненциальным backoff; всего до [MAX_ATTEMPTS] попыток.
 */
class UploadWorker(
    context: Context,
    params: WorkerParameters,
) : CoroutineWorker(context, params) {

    override suspend fun doWork(): Result {
        val appContext = applicationContext
        val database = CaptureDatabase.get(appContext)
        val settings = CloudSettingsStore(appContext).load()
        val client = CloudClientFactory.create(appContext, settings)
        val appVersion = runCatching {
            appContext.packageManager
                .getPackageInfo(appContext.packageName, 0)
                .versionName
        }.getOrNull() ?: "0.1.0"

        val uploader = BatchUploader(
            expenseDao = database.pendingExpenseDao(),
            photoDao = database.pendingPhotoDao(),
            client = client,
            settings = settings,
            appVersion = appVersion,
            noteDao = database.noteDao(),
        )
        return try {
            uploader.uploadPending { done, total ->
                setProgress(
                    Data.Builder()
                        .putInt(PROGRESS_DONE, done)
                        .putInt(PROGRESS_TOTAL, total)
                        .build(),
                )
            }
            Result.success()
        } catch (error: Exception) {
            Log.e(TAG, "upload attempt ${runAttemptCount + 1} failed", error)
            if (runAttemptCount + 1 < MAX_ATTEMPTS) Result.retry() else Result.failure()
        }
    }

    companion object {
        private const val TAG = "UploadWorker"
        private const val MAX_ATTEMPTS = 5

        /** Ключи WorkInfo.progress для экрана «Синк». */
        const val PROGRESS_DONE = "progress_done"
        const val PROGRESS_TOTAL = "progress_total"
    }
}
