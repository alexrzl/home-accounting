package com.finance.capture.update

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

/** JVM-тест fallback-кандидатов URL APK (зеркало manifest.json → имя APK). */
class ArtifactCandidatesTest {

    private val artifact = PlatformArtifact(
        url = "https://github.com/o/r/releases/download/v0.9.0/finance-0.9.0.apk",
        signature = "sig",
        sha256 = "aa",
    )

    @Test
    fun primaryUrlComesFirst() {
        val candidates = artifactCandidates(artifact, listOf("https://vps.invalid/finance/manifest.json"))
        assertEquals(artifact.url, candidates.first())
    }

    @Test
    fun mirrorManifestIsReplacedWithApkName() {
        val candidates = artifactCandidates(
            artifact,
            listOf("https://vps.invalid/finance/manifest.json"),
        )
        assertEquals(
            listOf(artifact.url, "https://vps.invalid/finance/finance-0.9.0.apk"),
            candidates,
        )
    }

    @Test
    fun duplicateMirrorCandidateIsDeduped() {
        val candidates = artifactCandidates(
            artifact,
            listOf("https://github.com/o/r/releases/download/v0.9.0/manifest.json"),
        )
        // Зеркало резолвится в тот же URL, что и artifact.url → дедупликация.
        assertEquals(listOf(artifact.url), candidates)
    }

    @Test
    fun nonManifestMirrorsAreSkipped() {
        val candidates = artifactCandidates(artifact, listOf("https://vps.invalid/finance/other.json"))
        assertEquals(1, candidates.size)
        assertFalse(candidates.contains("https://vps.invalid/finance/other.json"))
    }

    @Test
    fun signedUrlQueryIsStrippedFromFileName() {
        val signed = artifact.copy(
            url = "https://s3.invalid/finance-0.9.0.apk?X-Amz-Signature=abc#frag",
        )
        val candidates = artifactCandidates(signed, listOf("https://vps.invalid/finance/manifest.json"))
        assertEquals(
            listOf(signed.url, "https://vps.invalid/finance/finance-0.9.0.apk"),
            candidates,
        )
    }
}
