package com.finance.capture.cloud

import android.content.Context
import androidx.work.BackoffPolicy
import androidx.work.Constraints
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import java.util.concurrent.TimeUnit

/**
 * Постановка отправки в WorkManager (FR-AND-03): одно уникальное work-имя,
 * экспоненциальный backoff. Сеть требуется только для remote-провайдеров —
 * local-folder работает и офлайн (NFR-02).
 */
object UploadScheduler {

    const val WORK_NAME = "receipt-upload"

    fun schedule(context: Context) {
        val settings = CloudSettingsStore(context.applicationContext).load()
        val constraints = Constraints.Builder().apply {
            if (settings.provider != CloudSettingsStore.PROVIDER_LOCAL) {
                setRequiredNetworkType(NetworkType.CONNECTED)
            }
        }.build()

        val request = OneTimeWorkRequestBuilder<UploadWorker>()
            .setConstraints(constraints)
            .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 30, TimeUnit.SECONDS)
            .build()

        WorkManager.getInstance(context.applicationContext)
            .enqueueUniqueWork(WORK_NAME, ExistingWorkPolicy.APPEND_OR_REPLACE, request)
    }
}
