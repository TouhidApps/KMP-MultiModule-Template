package bd.kmp.network

import app.cash.turbine.test
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class RefreshingTokenProviderTest {

    private val old = AuthTokens(access = "access-1", refresh = "refresh-1")
    private val new = AuthTokens(access = "access-2", refresh = "refresh-2")

    private class MemoryStore(var tokens: AuthTokens?) : TokenStore {
        override suspend fun load() = tokens
        override suspend fun save(tokens: AuthTokens) { this.tokens = tokens }
        override suspend fun clear() { tokens = null }
    }

    private class FakeRefresher(private val result: RefreshResult) : TokenRefresher {
        val sent = mutableListOf<String>()
        override suspend fun refresh(refreshToken: String): RefreshResult {
            sent += refreshToken
            delay(10)                          // lets racing callers pile up
            return result
        }
    }

    @Test
    fun refreshKeepsAndReturnsTheRotatedPair() = runTest {
        val store = MemoryStore(old)
        val refresher = FakeRefresher(RefreshResult.Refreshed(new))
        val provider = RefreshingTokenProvider(store, refresher, SessionSignal())

        assertEquals(new, provider.refresh(expired = old))
        assertEquals(new, store.tokens)
        assertEquals(listOf("refresh-1"), refresher.sent)
    }

    @Test
    fun requestsFailingTogetherRefreshOnce() = runTest {
        val store = MemoryStore(old)
        val refresher = FakeRefresher(RefreshResult.Refreshed(new))
        val provider = RefreshingTokenProvider(store, refresher, SessionSignal())

        val results = List(5) { async { provider.refresh(expired = old) } }.awaitAll()

        assertEquals(List(5) { new }, results)
        // A refresh token works once: a second call would end the session.
        assertEquals(listOf("refresh-1"), refresher.sent)
    }

    @Test
    fun aLateCallerGetsThePairAnotherCallerAlreadyFetched() = runTest {
        val store = MemoryStore(new)
        val refresher = FakeRefresher(RefreshResult.Refreshed(AuthTokens("x", "y")))
        val provider = RefreshingTokenProvider(store, refresher, SessionSignal())

        assertEquals(new, provider.refresh(expired = old))
        assertEquals(emptyList(), refresher.sent)
    }

    @Test
    fun aRejectedRefreshTokenSignsOut() = runTest {
        val store = MemoryStore(old)
        val signal = SessionSignal()
        val provider = RefreshingTokenProvider(store, FakeRefresher(RefreshResult.Rejected), signal)

        signal.signedOut.test {
            assertNull(provider.refresh(expired = old))
            awaitItem()
        }
        assertNull(store.tokens)
    }

    @Test
    fun noConnectionKeepsTheTokensForLater() = runTest {
        val store = MemoryStore(old)
        val signal = SessionSignal()
        val provider = RefreshingTokenProvider(store, FakeRefresher(RefreshResult.Failed), signal)

        signal.signedOut.test {
            assertNull(provider.refresh(expired = old))
            expectNoEvents()
        }
        assertEquals(old, store.tokens)
    }

    @Test
    fun withoutARefreshTokenNothingIsSent() = runTest {
        val refresher = FakeRefresher(RefreshResult.Refreshed(new))
        val provider = RefreshingTokenProvider(MemoryStore(AuthTokens("a", null)), refresher, SessionSignal())

        assertNull(provider.refresh(expired = AuthTokens("a", null)))
        assertEquals(emptyList(), refresher.sent)
    }

    @Test
    fun signedOutUsersHaveNoTokens() = runTest {
        val provider = RefreshingTokenProvider(MemoryStore(null), FakeRefresher(RefreshResult.Failed), SessionSignal())

        assertNull(provider.current())
        assertNull(provider.refresh(expired = null))
    }
}
