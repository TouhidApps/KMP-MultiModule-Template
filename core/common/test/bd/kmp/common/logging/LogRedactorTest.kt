package bd.kmp.common.logging

import kotlin.test.Test
import kotlin.test.assertEquals

class LogRedactorTest {

    private fun masked(text: String) = LogRedactor.redact(text)

    @Test
    fun emailsTokensAndSecretsAreMasked() {
        assertEquals("sent to ***", masked("sent to sam.lee@example.com"))
        assertEquals("Authorization: Bearer ***", masked("Authorization: Bearer abc.DEF-123_x"))
        assertEquals("token *** seen", masked("token eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2ln seen"))
        assertEquals("password=*** next", masked("password=hunter2 next"))
        assertEquals("\"token\": *** }", masked("\"token\": \"x9y8z7\" }"))
    }

    @Test
    fun queryStringsLongNumbersAndAddressesAreMasked() {
        assertEquals("GET /api/v1/users?***", masked("GET /api/v1/users?email=a&page=2"))
        assertEquals("call *** now", masked("call +880 1711 223344 now"))
        assertEquals("card ***", masked("card 4111111111111111"))
        assertEquals("from ***", masked("from 192.168.10.24"))
    }

    @Test
    fun ordinaryTextStaysAsItIs() {
        val text = "HTTP 500 after 3 tries in profile.data (build 12)"
        assertEquals(text, masked(text))
    }
}
