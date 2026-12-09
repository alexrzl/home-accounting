package com.finance.capture.cloud

import java.io.File

/**
 * Dev/local-folder провайдер (AI_SPEC §8.3): пишет в app-private «облако».
 * Используется для smoke/тестов без реального endpoint; формат файлов идентичен WebDAV/S3.
 */
class LocalFolderClient(private val root: File) : CloudClient {

    override suspend fun mkdir(path: String) {
        File(root, path).mkdirs()
    }

    override suspend fun put(path: String, data: ByteArray) {
        val target = File(root, path)
        target.parentFile?.mkdirs()
        target.writeBytes(data)
    }

    override suspend fun get(path: String): ByteArray? {
        val target = File(root, path)
        return if (target.isFile) target.readBytes() else null
    }
}
