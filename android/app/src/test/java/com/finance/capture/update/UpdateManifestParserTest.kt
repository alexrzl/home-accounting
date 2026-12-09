package com.finance.capture.update

import org.json.JSONException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** JVM-тест парсинга update-манифеста §7.6 (валидный / нет android / некорректный). */
class UpdateManifestParserTest {

    private val valid = """
        {
          "version": "0.9.0",
          "pub_date": "2026-12-09T00:00:00Z",
          "notes": "release notes",
          "platforms": {
            "android": {"url": "https://example.invalid/finance-0.9.0.apk", "signature": "AAAA", "sha256": "BBBB"},
            "windows-x86_64": {"url": "https://example.invalid/f.exe", "signature": "CCCC", "sha256": "DDDD"}
          },
          "mirrors": ["https://mirror.invalid/releases/download/v0.9.0/manifest.json"]
        }
    """.trimIndent()

    @Test
    fun parsesValidManifest() {
        val m = UpdateManifestParser.parse(valid)
        assertEquals("0.9.0", m.version)
        assertEquals("release notes", m.notes)
        assertEquals(2, m.platforms.size)
        assertTrue(m.platforms.containsKey("android"))
        assertEquals("https://example.invalid/finance-0.9.0.apk", m.platforms["android"]?.url)
        assertEquals("AAAA", m.platforms["android"]?.signature)
        assertEquals("BBBB", m.platforms["android"]?.sha256)
        assertEquals(listOf("https://mirror.invalid/releases/download/v0.9.0/manifest.json"), m.mirrors)
    }

    @Test
    fun manifestWithoutAndroidPlatform() {
        val json = """
            {"version":"0.9.0","pub_date":"2026-12-09T00:00:00Z","notes":"",
             "platforms":{"windows-x86_64":{"url":"u","signature":"s","sha256":"h"}},
             "mirrors":[]}
        """.trimIndent()
        val m = UpdateManifestParser.parse(json)
        assertFalse(m.platforms.containsKey("android"))
    }

    @Test(expected = JSONException::class)
    fun malformedJsonThrows() {
        UpdateManifestParser.parse("{not json")
    }

    @Test(expected = JSONException::class)
    fun missingVersionThrows() {
        UpdateManifestParser.parse(
            """{"platforms":{"android":{"url":"u","signature":"s","sha256":"h"}}}"""
        )
    }

    @Test
    fun mirrorsMayBeAbsent() {
        val m = UpdateManifestParser.parse(
            """{"version":"0.9.0","platforms":{"android":{"url":"u","signature":"s","sha256":"h"}}}"""
        )
        assertTrue(m.mirrors.isEmpty())
    }
}
