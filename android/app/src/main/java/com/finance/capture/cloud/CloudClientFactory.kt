package com.finance.capture.cloud

import android.content.Context
import java.io.File

object CloudClientFactory {

    fun create(context: Context, settings: CloudSettings): CloudClient {
        val inner: CloudClient = when (settings.provider) {
            CloudSettingsStore.PROVIDER_WEBDAV ->
                WebDavClient(settings.url, settings.root, settings.token)

            // Яндекс Диск по REST API — доступ только к папке приложения (app:/):
            // WebDAV API не принимает токены с правом cloud_api:disk.app_folder.
            CloudSettingsStore.PROVIDER_YANDEX ->
                YandexDiskClient(settings.url, settings.root, settings.token)

            CloudSettingsStore.PROVIDER_LOCAL ->
                LocalFolderClient(File(context.filesDir, "cloud-sim"))

            // Android MVP не реализует S3 — явная ошибка вместо молчаливого fall-through в local.
            "s3" -> throw IllegalStateException(
                "S3 не поддерживается Android-клиентом; используйте WebDAV, Яндекс Диск или local"
            )

            else -> throw IllegalStateException("Неизвестный провайдер: ${settings.provider}")
        }

        return if (settings.encryptionRequired) {
            val key = settings.familyKeyB64?.let { FamilyKey.fromBase64(it) }
                ?: throw IllegalStateException(
                    "E2E включён, но семейный ключ отсутствует — выполните pairing с ПК"
                )
            EncryptedCloudClient(inner, key)
        } else {
            inner
        }
    }
}
