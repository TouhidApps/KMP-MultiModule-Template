package bd.kmp.network

data class AuthTokens(val access: String, val refresh: String?) {
    /** Tokens never appear in logs or crash reports. */
    override fun toString(): String = "AuthTokens(***)"
}

/**
 * Supplies bearer tokens to the client. [RefreshingTokenProvider] is the
 * app's; [NoTokenProvider] is for apps without sign-in.
 */
interface TokenProvider {
    /** The stored tokens, or null when signed out. */
    suspend fun current(): AuthTokens?

    /**
     * Called on a 401 answered to a request sent with [expired]. Return fresh
     * tokens, or null to give up (the request fails with its 401).
     */
    suspend fun refresh(expired: AuthTokens?): AuthTokens?
}

/** For apps without sign-in: no Authorization header is ever sent. */
object NoTokenProvider : TokenProvider {
    override suspend fun current(): AuthTokens? = null
    override suspend fun refresh(expired: AuthTokens?): AuthTokens? = null
}

/**
 * Where the tokens are kept. app/shared implements it with `core/security`'s
 * `SecureStorage` (`SecureTokenStore`), so this module never sees how.
 */
interface TokenStore {
    suspend fun load(): AuthTokens?
    suspend fun save(tokens: AuthTokens)
    suspend fun clear()
}
