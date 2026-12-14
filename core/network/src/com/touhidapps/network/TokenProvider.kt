package com.touhidapps.network

data class AuthTokens(val access: String, val refresh: String?)

/**
 * Supplies bearer tokens to the client. Implement it where tokens are stored
 * securely (never in preferences or code) and bind it in app/shared.
 */
interface TokenProvider {
    /** The stored tokens, or null when signed out. */
    suspend fun current(): AuthTokens?

    /** Called on a 401. Return fresh tokens, or null to give up (signed out). */
    suspend fun refresh(): AuthTokens?
}

/** For apps without sign-in: no Authorization header is ever sent. */
object NoTokenProvider : TokenProvider {
    override suspend fun current(): AuthTokens? = null
    override suspend fun refresh(): AuthTokens? = null
}
