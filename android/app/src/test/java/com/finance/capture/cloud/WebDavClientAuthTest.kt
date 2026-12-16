package com.finance.capture.cloud

import okhttp3.Credentials
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** OAuth Яндекса (`oauth:<access_token>`) и Basic (`user:password`) в WebDavClient. */
class WebDavClientAuthTest {

    @Test
    fun basicTokenUsesBasicAuthorization() {
        assertEquals(
            Credentials.basic("user", "pa:ss"),
            WebDavClient.authorizationHeader("user:pa:ss"),
        )
    }

    @Test
    fun oauthTokenUsesOAuthScheme() {
        assertEquals("OAuth AQAAA_token", WebDavClient.authorizationHeader("oauth:AQAAA_token"))
    }

    @Test
    fun oauthTokenIsTrimmed() {
        assertEquals("OAuth token", WebDavClient.authorizationHeader(" oauth:token "))
    }

    @Test
    fun oauthPrefixWithoutTokenIsRejected() {
        assertNull(WebDavClient.authorizationHeader("oauth:"))
    }

    @Test
    fun blankAndMalformedTokensAreIgnored() {
        assertNull(WebDavClient.authorizationHeader(null))
        assertNull(WebDavClient.authorizationHeader("   "))
        assertNull(WebDavClient.authorizationHeader("bare-token"))
    }
}
