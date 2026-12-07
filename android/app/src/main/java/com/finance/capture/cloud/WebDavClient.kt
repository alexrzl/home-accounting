package com.finance.capture.cloud

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.Credentials
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException

/**
 * WebDAV-провайдер (FR-CLD-01; Яндекс.Диск/Nextcloud): MKCOL + PUT.
 * Токен — "user:password" (конвенция DECISIONS §10), уходит Basic-auth.
 * Остальные HTTP-операции (GET/DELETE/list) появятся на PC-стороне (Спринт 4).
 */
class WebDavClient(
    private val baseUrl: String,
    private val root: String,
    token: String?,
) : CloudClient {

    private val client = OkHttpClient()

    private val authorization: String? = token
        ?.takeIf { it.isNotBlank() }
        ?.let { raw ->
            val parts = raw.split(":", limit = 2)
            if (parts.size == 2) Credentials.basic(parts[0], parts[1]) else null
        }

    private fun url(path: String): String {
        val base = baseUrl.trimEnd('/')
        val rootPart = root.trim('/')
        val pathPart = path.trim('/')
        return if (rootPart.isEmpty()) "$base/$pathPart" else "$base/$rootPart/$pathPart"
    }

    private fun Request.Builder.withAuth(): Request.Builder =
        if (authorization != null) header("Authorization", authorization) else this

    override suspend fun mkdir(path: String) = withContext(Dispatchers.IO) {
        val request = Request.Builder()
            .url(url(path))
            .method("MKCOL", null)
            .withAuth()
            .build()
        client.newCall(request).execute().use { response ->
            // 405 = уже существует — не ошибка для MKCOL.
            if (response.code !in 200..299 && response.code != 405) {
                throw IOException("MKCOL ${response.code} for ${url(path)}")
            }
        }
    }

    override suspend fun put(path: String, data: ByteArray) = withContext(Dispatchers.IO) {
        val body = data.toRequestBody("application/octet-stream".toMediaType())
        val request = Request.Builder()
            .url(url(path))
            .put(body)
            .withAuth()
            .build()
        client.newCall(request).execute().use { response ->
            if (!response.isSuccessful) {
                throw IOException("PUT ${response.code} for ${url(path)}")
            }
        }
    }
}
