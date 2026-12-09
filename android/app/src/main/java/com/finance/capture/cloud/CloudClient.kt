package com.finance.capture.cloud

/**
 * Минимальный контракт облака для Android-захвата (Спринт 3, FR-CLD-01):
 * создание папки батча и атомарная запись файла (manifest пишется последним).
 * Спринт 7 (FR-AND-04): чтение outbox-статусов через [get].
 */
interface CloudClient {
    suspend fun mkdir(path: String)

    suspend fun put(path: String, data: ByteArray)

    /** Читает файл из облака; `null`, если файла нет (404 / отсутствует локально). */
    suspend fun get(path: String): ByteArray?
}
