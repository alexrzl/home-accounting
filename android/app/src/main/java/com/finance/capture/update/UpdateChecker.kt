package com.finance.capture.update

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONArray
import org.json.JSONException
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.security.MessageDigest
import java.util.Base64
import java.util.concurrent.TimeUnit

/** Артефакт одной платформы в update-манифесте (контракт §7.6). */
data class PlatformArtifact(val url: String, val signature: String, val sha256: String)

/** Update-манифест §7.6: version, pub_date, notes, platforms, mirrors. */
data class UpdateManifest(
    val version: String,
    val pubDate: String,
    val notes: String,
    val platforms: Map<String, PlatformArtifact>,
    val mirrors: List<String>,
)

object UpdateManifestParser {

    /** @throws JSONException если JSON некорректен или отсутствуют обязательные поля. */
    fun parse(json: String): UpdateManifest {
        val obj = JSONObject(json)
        val platformsObj = obj.getJSONObject("platforms")
        val keys = platformsObj.keys()
        val platforms = buildMap {
            while (keys.hasNext()) {
                val key = keys.next()
                val p = platformsObj.getJSONObject(key)
                put(
                    key,
                    PlatformArtifact(
                        url = p.getString("url"),
                        signature = p.getString("signature"),
                        sha256 = p.getString("sha256"),
                    ),
                )
            }
        }
        val mirrorsArr = obj.optJSONArray("mirrors") ?: JSONArray()
        val mirrors = buildList {
            for (i in 0 until mirrorsArr.length()) add(mirrorsArr.getString(i))
        }
        return UpdateManifest(
            version = obj.getString("version"),
            pubDate = obj.optString("pub_date", ""),
            notes = obj.optString("notes", ""),
            platforms = platforms,
            mirrors = mirrors,
        )
    }
}

/** Семантическое сравнение версий x.y.z (числа; всё иное — некорректная версия). */
object SemVer {

    data class Version(val major: Int, val minor: Int, val patch: Int) : Comparable<Version> {
        override fun compareTo(other: Version): Int =
            compareValuesBy(this, other, { it.major }, { it.minor }, { it.patch })

        override fun toString(): String = "$major.$minor.$patch"
    }

    /** Строго x.y.z (неотрицательные числа); иначе — `null`. */
    fun parse(raw: String): Version? {
        val parts = raw.trim().split('.')
        if (parts.size != 3) return null
        val major = parts[0].toIntOrNull() ?: return null
        val minor = parts[1].toIntOrNull() ?: return null
        val patch = parts[2].toIntOrNull() ?: return null
        if (major < 0 || minor < 0 || patch < 0) return null
        return Version(major, minor, patch)
    }
}

private const val MANIFEST_FILE = "manifest.json"

/**
 * Кандидаты URL APK: основной artifact.url + зеркала, где `manifest.json`
 * в конце URL зеркала заменяется на имя файла APK (fallback при недоступности основного URL).
 * Query/fragment из artifact.url отбрасываются: подписанные ссылки S3 несут `?X-Amz-*`.
 */
fun artifactCandidates(artifact: PlatformArtifact, mirrors: List<String>): List<String> {
    val fileName = artifact.url
        .substringBefore('?')
        .substringBefore('#')
        .substringAfterLast('/')
        .ifEmpty { "finance.apk" }
    val candidates = mutableListOf(artifact.url)
    for (mirror in mirrors) {
        val base = mirror.trimEnd('/')
        if (base.endsWith(MANIFEST_FILE)) {
            val candidate = base.removeSuffix(MANIFEST_FILE) + fileName
            if (candidate !in candidates) candidates.add(candidate)
        }
    }
    return candidates
}

/** Итог скачивания (после полной проверки sha256 + подписи). */
sealed class UpdateResult {
    data class NoUpdate(val current: String, val latest: String) : UpdateResult()
    data class Available(val version: String, val notes: String, val file: File) : UpdateResult()
    data class Error(val message: String) : UpdateResult()
}

/** Итог проверки манифеста (до скачивания). */
sealed class CheckResult {
    data class NoUpdate(val current: String, val latest: String) : CheckResult()
    data class UpdateAvailable(val version: String, val notes: String, val manifest: UpdateManifest) : CheckResult()
    data class Error(val message: String) : CheckResult()
}

/**
 * Проверка и скачивание обновления APK (FR-AND-07).
 * Сетевые операции выполняются на Dispatchers.IO; сетевой таймаут OkHttp — 10 c.
 */
class UpdateChecker(
    private val manifestUrl: String,
    private val currentVersion: String,
    private val pubkeyHex: String,
    private val maxBytes: Long = MAX_APK_BYTES,
) {
    private val client: OkHttpClient = OkHttpClient.Builder()
        .connectTimeout(10, TimeUnit.SECONDS)
        .readTimeout(10, TimeUnit.SECONDS)
        .build()

    /** Загружает манифест, выбирает платформу android и сравнивает версии. */
    suspend fun check(): CheckResult = withContext(Dispatchers.IO) {
        if (manifestUrl.isBlank()) return@withContext CheckResult.Error(MSG_SOURCE_NOT_CONFIGURED)
        val manifest = try {
            UpdateManifestParser.parse(fetchString(manifestUrl))
        } catch (e: Exception) {
            return@withContext CheckResult.Error(
                "ошибка чтения манифеста: ${e.message ?: e.javaClass.simpleName}"
            )
        }
        if (manifest.platforms["android"] == null) {
            return@withContext CheckResult.Error("в манифесте нет платформы android")
        }
        val latest = SemVer.parse(manifest.version)
            ?: return@withContext CheckResult.Error("некорректная версия в манифесте: ${manifest.version}")
        val current = SemVer.parse(currentVersion)
            ?: return@withContext CheckResult.Error("некорректная текущая версия: $currentVersion")
        if (latest <= current) return@withContext CheckResult.NoUpdate(current.toString(), latest.toString())
        CheckResult.UpdateAvailable(manifest.version, manifest.notes, manifest)
    }

    /**
     * Скачивает APK во [updatesDir]/finance-<version>.apk с fallback по mirrors,
     * проверяет лимит размера, sha256 и Ed25519-подпись.
     */
    suspend fun download(manifest: UpdateManifest, updatesDir: File): UpdateResult =
        withContext(Dispatchers.IO) {
            val artifact = manifest.platforms["android"]
                ?: return@withContext UpdateResult.Error("в манифесте нет платформы android")
            updatesDir.mkdirs()
            val target = File(updatesDir, "finance-${manifest.version}.apk")
            val errors = mutableListOf<String>()
            for (url in artifactCandidates(artifact, manifest.mirrors)) {
                val error = downloadCandidate(url, artifact, manifest.version, target)
                if (error == null) {
                    return@withContext UpdateResult.Available(manifest.version, manifest.notes, target)
                }
                errors.add("$url: $error")
            }
            UpdateResult.Error(errors.joinToString("; "))
        }

    private fun fetchString(url: String): String {
        val request = Request.Builder().url(url).get().build()
        client.newCall(request).execute().use { response ->
            if (!response.isSuccessful) throw IOException("HTTP ${response.code} для $url")
            return response.body.string()
        }
    }

    /** Скачивает один URL и проверяет размер/sha256/подпись; null = успех, иначе текст ошибки. */
    private fun downloadCandidate(
        url: String,
        artifact: PlatformArtifact,
        version: String,
        target: File,
    ): String? {
        val verifier = UpdateCrypto.verifier(pubkeyHex) ?: return "некорректный публичный ключ"
        // Подпись привязана к версии: Ed25519(version || '\n' || apk).
        val versionBytes = version.toByteArray(Charsets.UTF_8)
        verifier.update(versionBytes, 0, versionBytes.size)
        verifier.update(byteArrayOf('\n'.code.toByte()), 0, 1)
        val request = Request.Builder().url(url).get().build()
        val response = try {
            client.newCall(request).execute()
        } catch (e: IOException) {
            return "сеть: ${e.message ?: e.javaClass.simpleName}"
        }
        response.use { resp ->
            if (!resp.isSuccessful) return "HTTP ${resp.code}"
            val body = resp.body
            if (body.contentLength() > maxBytes) return "артефакт больше $MAX_APK_MB МБ"

            val digest = MessageDigest.getInstance("SHA-256")
            val tmp = File(target.parentFile, "$version.tmp")
            var total = 0L
            var tooLarge = false
            try {
                body.byteStream().use { input ->
                    FileOutputStream(tmp).use { output ->
                        val buffer = ByteArray(64 * 1024)
                        while (true) {
                            val read = input.read(buffer)
                            if (read == -1) break
                            total += read
                            if (total > maxBytes) {
                                tooLarge = true
                                break
                            }
                            digest.update(buffer, 0, read)
                            verifier.update(buffer, 0, read)
                            output.write(buffer, 0, read)
                        }
                    }
                }
            } catch (e: IOException) {
                tmp.delete()
                return "сеть: ${e.message ?: e.javaClass.simpleName}"
            }
            if (tooLarge) {
                tmp.delete()
                return "артефакт больше $MAX_APK_MB МБ"
            }

            val actual = digest.digest().joinToString("") { "%02x".format(it.toInt() and 0xff) }
            if (!actual.equals(artifact.sha256, ignoreCase = true)) {
                tmp.delete()
                return "sha256 не совпадает"
            }
            val sig = try {
                Base64.getDecoder().decode(artifact.signature.trim())
            } catch (e: IllegalArgumentException) {
                tmp.delete()
                return "некорректная подпись (base64)"
            }
            if (sig.size != 64 || !verifier.verifySignature(sig)) {
                tmp.delete()
                return "некорректная подпись"
            }

            if (!tmp.renameTo(target)) {
                tmp.copyTo(target, overwrite = true)
                tmp.delete()
            }
        }
        return null
    }

    companion object {
        const val MAX_APK_MB = 200L
        const val MAX_APK_BYTES = MAX_APK_MB * 1024 * 1024
        const val MSG_SOURCE_NOT_CONFIGURED = "источник обновлений не настроен"
    }
}
