package com.finance.capture.cloud

/**
 * Минимальный контракт облака для Android-захвата (Спринт 3, FR-CLD-01):
 * создание папки батча и атомарная запись файла (manifest пишется последним).
 */
interface CloudClient {
    suspend fun mkdir(path: String)

    suspend fun put(path: String, data: ByteArray)
}
