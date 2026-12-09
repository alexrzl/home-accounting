package com.finance.capture.cloud

/**
 * E2E-обёртка (DECISIONS §10): каждый файл batча уходит контейнером HFE1,
 * AAD = нормализованный путь файла относительно корня облака.
 */
class EncryptedCloudClient(
    private val inner: CloudClient,
    private val familyKey: FamilyKey,
) : CloudClient {

    override suspend fun mkdir(path: String) {
        inner.mkdir(path)
    }

    override suspend fun put(path: String, data: ByteArray) {
        inner.put(path, Hfe1.encrypt(familyKey, normalizeAad(path).toByteArray(Charsets.UTF_8), data))
    }

    override suspend fun get(path: String): ByteArray? {
        val container = inner.get(path) ?: return null
        return Hfe1.decrypt(familyKey, normalizeAad(path).toByteArray(Charsets.UTF_8), container)
    }
}

/** Аналог PC `normalize_aad`: схлопывание '/', без ведущего/замыкающего. */
fun normalizeAad(path: String): String =
    path.split('/').filter { it.isNotEmpty() }.joinToString("/")
