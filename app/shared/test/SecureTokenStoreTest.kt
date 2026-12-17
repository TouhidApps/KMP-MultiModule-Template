package bd.kmp.app

import bd.kmp.network.AuthTokens
import bd.kmp.security.InMemorySecureStorage
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class SecureTokenStoreTest {

    @Test
    fun keepsBothTokensInSecureStorage() = runTest {
        val storage = InMemorySecureStorage()
        val store = SecureTokenStore(storage)

        store.save(AuthTokens(access = "a1", refresh = "r1"))

        assertEquals(AuthTokens(access = "a1", refresh = "r1"), store.load())
        assertEquals("r1", storage.get("auth.refresh_token"))
    }

    @Test
    fun aNewPairReplacesTheOldOneAndClearForgetsIt() = runTest {
        val store = SecureTokenStore(InMemorySecureStorage())
        store.save(AuthTokens(access = "a1", refresh = "r1"))

        store.save(AuthTokens(access = "a2", refresh = null))
        assertEquals(AuthTokens(access = "a2", refresh = null), store.load())

        store.clear()
        assertNull(store.load())
    }
}
