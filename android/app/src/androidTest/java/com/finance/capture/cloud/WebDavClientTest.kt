package com.finance.capture.cloud

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * MKCOL одноуровневый (RFC 4918 §9.3.1): mkdir должен создавать каждый уровень пути,
 * иначе на чистом аккаунте первый аплоад падает 409 (Blocker B1 ревью Спринта 3).
 */
class WebDavClientTest {

    @Test
    fun levelsBuildEachParent() {
        assertEquals(
            listOf(
                "home-finance",
                "home-finance/inbox",
                "home-finance/inbox/device",
                "home-finance/inbox/device/batch",
            ),
            WebDavClient.levels("/home-finance//inbox/device/batch/"),
        )
    }

    @Test
    fun levelsHandleSingleSegment() {
        assertEquals(listOf("home-finance"), WebDavClient.levels("home-finance"))
    }
}
