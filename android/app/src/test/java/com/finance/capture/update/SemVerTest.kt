package com.finance.capture.update

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** JVM-тест semver-сравнения (числа x.y.z; иначе — некорректная версия). */
class SemVerTest {

    @Test
    fun parsesValidVersion() {
        assertEquals("0.8.0", SemVer.parse("0.8.0")?.toString())
        assertEquals("1.2.3", SemVer.parse(" 1.2.3 ".trim())?.toString())
    }

    @Test
    fun comparesNumeric() {
        assertTrue(SemVer.parse("0.8.0")!! > SemVer.parse("0.7.9")!!)
        assertTrue(SemVer.parse("1.0.0")!! > SemVer.parse("0.9.9")!!)
        assertTrue(SemVer.parse("0.8.1")!! > SemVer.parse("0.8.0")!!)
        assertEquals(SemVer.parse("0.8.0"), SemVer.parse("0.8.0"))
    }

    @Test
    fun invalidVersionsAreNull() {
        assertNull(SemVer.parse(""))
        assertNull(SemVer.parse("0.8"))
        assertNull(SemVer.parse("0.8.0.1"))
        assertNull(SemVer.parse("0.8.x"))
        assertNull(SemVer.parse("v0.8.0"))
        assertNull(SemVer.parse("0.8.0-beta"))
        assertNull(SemVer.parse("-1.0.0"))
    }
}
