package com.finance.capture.cloud

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** REST-провайдер Яндекса: путь app:/ и заголовок OAuth. */
class YandexDiskClientTest {

    @Test
    fun apiPathUsesAppFolder() {
        assertEquals("app:/", YandexDiskClient.apiPath("", ""))
        assertEquals(
            "app:/home-finance/inbox",
            YandexDiskClient.apiPath("", "/home-finance//inbox/"),
        )
        assertEquals("app:/sub/home-finance", YandexDiskClient.apiPath("/sub/", "home-finance"))
        assertEquals("app:/sub", YandexDiskClient.apiPath("sub/", ""))
    }

    @Test
    fun oauthAuthorizationHeader() {
        assertEquals("OAuth AQAAA_token", YandexDiskClient.oauthAuthorization("oauth:AQAAA_token"))
        assertEquals("OAuth token", YandexDiskClient.oauthAuthorization("  token  "))
        assertNull(YandexDiskClient.oauthAuthorization(null))
        assertNull(YandexDiskClient.oauthAuthorization("   "))
        assertNull(YandexDiskClient.oauthAuthorization("oauth:"))
        assertNull(YandexDiskClient.oauthAuthorization("bad token"))
    }
}
