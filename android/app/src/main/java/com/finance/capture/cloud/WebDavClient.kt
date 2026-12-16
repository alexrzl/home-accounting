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
 * MKCOL одноуровневый (RFC 4918 §9.3.1), поэтому mkdir создаёт каждый уровень пути
 * от корня (иначе на чистом аккаунте первый аплоад падает 409).
 * Токен — "user:password" (DECISIONS §10), уходит Basic-auth; либо
 * "oauth:<access_token>" для OAuth Яндекса — уходит `Authorization: OAuth <token>`.
 */
class WebDavClient(
    private val baseUrl: String,
    private val root: String,
    token: String?,
) : CloudClient {

    private val client = OkHttpClient()

    private val authorization: String? = authorizationHeader(token)

    private fun url(path: String): String {
        val base = baseUrl.trimEnd('/')
        val rootPart = root.trim('/')
        val pathPart = path.trim('/')
        return if (rootPart.isEmpty()) "$base/$pathPart" else "$base/$rootPart/$pathPart"
    }

    private fun Request.Builder.withAuth(): Request.Builder =
        if (authorization != null) header("Authorization", authorization) else this

    override suspend fun mkdir(path: String) = withContext(Dispatchers.IO) {
        for (level in levels(path)) {
            val request = Request.Builder()
                .url(url(level))
                .method("MKCOL", null)
                .withAuth()
                .build()
            client.newCall(request).execute().use { response ->
                // 301/405/409 = уже существует/перемещён — не ошибка для MKCOL.
                val acceptable = response.code in 200..299 || response.code in setOf(301, 405, 409)
                if (!acceptable) {
                    throw IOException("MKCOL ${response.code} for ${url(level)}")
                }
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

    override suspend fun get(path: String): ByteArray? = withContext(Dispatchers.IO) {
        val request = Request.Builder()
            .url(url(path))
            .get()
            .withAuth()
            .build()
        client.newCall(request).execute().use { response ->
            when {
                response.isSuccessful -> response.body.bytes()
                response.code == 404 -> null
                else -> throw IOException("GET ${response.code} for ${url(path)}")
            }
        }
    }

    companion object {
        private const val OAUTH_PREFIX = "oauth:"

        /**
         * Заголовок Authorization: Basic для "user:password" (DECISIONS §10),
         * OAuth для "oauth:<access_token>" (Яндекс Диск WebDAV API).
         */
        fun authorizationHeader(token: String?): String? {
            val raw = token?.trim()?.takeIf { it.isNotEmpty() } ?: return null
            if (raw.startsWith(OAUTH_PREFIX)) {
                val access = raw.removePrefix(OAUTH_PREFIX)
                return access.takeIf { it.isNotEmpty() }?.let { "OAuth $it" }
            }
            val parts = raw.split(":", limit = 2)
            return if (parts.size == 2) Credentials.basic(parts[0], parts[1]) else null
        }

        /** Накопительные уровни пути: a → a/b → a/b/c (для одноуровневого MKCOL). */
        fun levels(path: String): List<String> {
            val segments = path.trim('/').split('/').filter { it.isNotEmpty() }
            return segments.indices.map { index ->
                segments.subList(0, index + 1).joinToString("/")
            }
        }
    }
}
