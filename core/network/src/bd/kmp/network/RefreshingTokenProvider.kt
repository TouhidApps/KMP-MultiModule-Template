package bd.kmp.network

import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * The app's [TokenProvider]: tokens from [store], refreshed by [refresher].
 *
 * - **Rotation:** each refresh token works once, so the new pair is saved
 *   before it is used.
 * - **One refresh at a time:** requests that fail together wait for one
 *   refresh and share its pair. A second refresh with the same token would
 *   look like theft to the server and end the session.
 * - **Rejected:** the tokens are cleared and [signal] tells the app to show
 *   sign-in. **No connection:** the tokens stay for the next try.
 */
class RefreshingTokenProvider(
    private val store: TokenStore,
    private val refresher: TokenRefresher,
    private val signal: SessionSignal,
) : TokenProvider {

    private val lock = Mutex()

    override suspend fun current(): AuthTokens? = store.load()

    override suspend fun refresh(expired: AuthTokens?): AuthTokens? = lock.withLock {
        val stored = store.load() ?: return@withLock null
        // Someone refreshed (or signed in) since this request was sent.
        if (expired != null && stored.access != expired.access) return@withLock stored
        val refreshToken = stored.refresh ?: return@withLock null
        when (val result = refresher.refresh(refreshToken)) {
            is RefreshResult.Refreshed -> {
                // The server may keep the refresh token; never lose it.
                val fresh = result.tokens.copy(refresh = result.tokens.refresh ?: refreshToken)
                store.save(fresh)
                fresh
            }
            RefreshResult.Rejected -> {
                store.clear()
                signal.notifySignedOut()
                null
            }
            RefreshResult.Failed -> null
        }
    }
}
