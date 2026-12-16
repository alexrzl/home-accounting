package com.finance.capture.cloud

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import org.json.JSONObject
import java.io.IOException

/**
 * Яндекс Диск по REST API с доступом только к папке приложения (`app:/`).
 * WebDAV API не принимает OAuth-токены с правом cloud_api:disk.app_folder (401),
 * поэтому для минимальных прав Android ходит в REST API:
 * список/метаданные, upload-href → PUT, download-href → GET (с OAuth-токеном),
 * создание папки PUT, удаление DELETE.
 * Токен — "oauth:<access_token>" (DECISIONS §10), заголовок Authorization: OAuth <token>.
 */
class YandexDiskClient(
    baseUrl: String,
    root: String,
    token: String?,
) : CloudClient {

    private val client = OkHttpClient()
    private val baseUrl = baseUrl.trimEnd('/')
    private val root = root.trim('/')
    private val authorization: String = oauthAuthorization(token)
        ?: throw IllegalStateException("Яндекс Диск требует OAuth-токен (oauth:<access_token>)")

    private class ApiHttpException(
        val httpCode: Int,
        val apiError: String,
        message: String,
    ) : IOException(message)

    private fun appRel(path: String): String =
        (root.split('/') + path.split('/')).filter { it.isNotEmpty() }.joinToString("/")

    private fun apiUrl(
        endpoint: String,
        rel: String,
        extra: Map<String, String> = emptyMap(),
    ): HttpUrl {
        val base = "$baseUrl/v1/disk$endpoint".toHttpUrlOrNull()
            ?: throw IOException("Некорректный URL Яндекс API: $baseUrl")
        val appPath = if (rel.isEmpty()) "app:/" else "app:/$rel"
        return base.newBuilder()
            .addQueryParameter("path", appPath)
            .apply { extra.forEach { (key, value) -> addQueryParameter(key, value) } }
            .build()
    }

    private fun authorized(url: HttpUrl): Request.Builder =
        Request.Builder().url(url).header("Authorization", authorization)

    private fun failure(prefix: String, response: Response): ApiHttpException {
        val body = response.body.string()
        val json = try {
            JSONObject(body)
        } catch (_: Exception) {
            null
        }
        val code = json?.optString("error").orEmpty()
        val description = json?.let {
            it.optString("description").ifEmpty { it.optString("message") }
        }.orEmpty()
        val message = listOf(code, description)
            .filter { it.isNotEmpty() }
            .joinToString(": ")
            .ifEmpty { body.take(200) }
        return ApiHttpException(response.code, code, "$prefix ${response.code}: $message")
    }

    /** Создание папки по уровням (PUT /resources); «уже существует» (409) — не ошибка. */
    private fun mkdirInternal(path: String) {
        val segments = (root.split('/') + path.split('/')).filter { it.isNotEmpty() }
        var cumulative = ""
        for (segment in segments) {
            cumulative = if (cumulative.isEmpty()) segment else "$cumulative/$segment"
            val url = apiUrl("/resources", cumulative)
            val request = authorized(url).put("".toRequestBody(null)).build()
            client.newCall(request).execute().use { response ->
                if (response.isSuccessful) return@use
                if (response.code == 409) {
                    val error = failure("MKCOL", response)
                    if (error.apiError == "DiskPathPointsToExistentDirectoryError") return@use
                    throw error
                }
                throw failure("MKCOL", response)
            }
        }
    }

    override suspend fun mkdir(path: String) = withContext(Dispatchers.IO) {
        mkdirInternal(path)
    }

    private fun uploadHref(path: String): String {
        val url = apiUrl("/resources/upload", appRel(path), mapOf("overwrite" to "true"))
        val request = authorized(url).get().build()
        client.newCall(request).execute().use { response ->
            if (!response.isSuccessful) throw failure("UPLOAD", response)
            val href = JSONObject(response.body.string()).optString("href")
            if (href.isEmpty()) throw IOException("UPLOAD: в ответе нет href")
            return href
        }
    }

    override suspend fun put(path: String, data: ByteArray) = withContext(Dispatchers.IO) {
        val parent = path.substringBeforeLast('/', "")
        val href = try {
            uploadHref(path)
        } catch (error: ApiHttpException) {
            val parentMissing = error.httpCode == 409 &&
                error.apiError == "DiskPathDoesntExistsError"
            if (error.httpCode != 404 && !parentMissing) throw error
            mkdirInternal(parent)
            uploadHref(path)
        }
        // На загрузочный href OAuth-токен не отправляется (документация Яндекса).
        val request = Request.Builder()
            .url(href)
            .put(data.toRequestBody("application/octet-stream".toMediaType()))
            .build()
        client.newCall(request).execute().use { response ->
            if (!response.isSuccessful) throw failure("PUT", response)
        }
    }

    override suspend fun get(path: String): ByteArray? = withContext(Dispatchers.IO) {
        val url = apiUrl("/resources/download", appRel(path))
        val request = authorized(url).get().build()
        val href: String? = client.newCall(request).execute().use { response ->
            when {
                response.code == 404 -> null
                !response.isSuccessful -> throw failure("DOWNLOAD", response)
                else -> JSONObject(response.body.string())
                    .optString("href")
                    .takeIf { it.isNotBlank() }
                    ?: throw IOException("DOWNLOAD: в ответе нет href")
            }
        }
        if (href == null) return@withContext null
        // Ссылку на скачивание запрашиваем с тем же OAuth-токеном.
        val download = Request.Builder()
            .url(href)
            .header("Authorization", authorization)
            .get()
            .build()
        client.newCall(download).execute().use { response ->
            when {
                response.isSuccessful -> response.body.bytes()
                response.code == 404 -> null
                else -> throw failure("GET", response)
            }
        }
    }

    companion object {
        fun oauthAuthorization(token: String?): String? {
            val raw = token?.trim()?.takeIf { it.isNotEmpty() } ?: return null
            val access = if (raw.startsWith("oauth:")) raw.removePrefix("oauth:") else raw
            if (access.isEmpty() || access.any { it.isWhitespace() }) return null
            return "OAuth $access"
        }

        /** Путь в схеме `app:/` с учётом Root-префикса (аналог ядра). */
        fun apiPath(root: String, path: String): String {
            val parts = (root.split('/') + path.split('/')).filter { it.isNotEmpty() }
            return if (parts.isEmpty()) "app:/" else "app:/${parts.joinToString("/")}"
        }
    }
}
