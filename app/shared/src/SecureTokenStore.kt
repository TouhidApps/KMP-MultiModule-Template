package bd.kmp.app

import bd.kmp.network.AuthTokens
import bd.kmp.network.TokenStore
import bd.kmp.security.SecureStorage

/**
 * Keeps the sign-in tokens in [SecureStorage]. It lives here because
 * core/network and core/security never depend on each other.
 */
class SecureTokenStore(private val storage: SecureStorage) : TokenStore {

    override suspend fun load(): AuthTokens? {
        val access = storage.get(ACCESS) ?: return null
        return AuthTokens(access = access, refresh = storage.get(REFRESH))
    }

    override suspend fun save(tokens: AuthTokens) {
        storage.put(ACCESS, tokens.access)
        val refresh = tokens.refresh
        if (refresh == null) storage.remove(REFRESH) else storage.put(REFRESH, refresh)
    }

    override suspend fun clear() {
        storage.remove(ACCESS)
        storage.remove(REFRESH)
    }

    private companion object {
        const val ACCESS = "auth.access_token"
        const val REFRESH = "auth.refresh_token"
    }
}
