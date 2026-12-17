package bd.kmp.security

import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * Small secrets, such as sign-in tokens. Never use preferences or the
 * database for them. Each app module binds its platform's implementation:
 *
 * | Platform | Implementation | Where the value is |
 * |---|---|---|
 * | Android | `AndroidSecureStorage` | encrypted with an AES-256-GCM key in the Android Keystore |
 * | iOS | `KeychainSecureStorage` | the Keychain, this device only |
 * | Desktop | `FileSecureStorage` | a file only the user can read (no OS keychain without extra libraries) |
 * | Web | [InMemorySecureStorage] | memory: a reload signs out, as browsers have no safe store |
 */
interface SecureStorage {
    suspend fun put(key: String, value: String)

    /** The value, or null when none is stored or it can no longer be read. */
    suspend fun get(key: String): String?

    suspend fun remove(key: String)

    /** Forgets every value (sign-out). */
    suspend fun clear()
}

/** Kept in memory only: for the web app and for tests. */
class InMemorySecureStorage : SecureStorage {
    private val lock = Mutex()
    private val values = mutableMapOf<String, String>()

    override suspend fun put(key: String, value: String) = lock.withLock { values[key] = value }

    override suspend fun get(key: String): String? = lock.withLock { values[key] }

    override suspend fun remove(key: String) {
        lock.withLock { values.remove(key) }
    }

    override suspend fun clear() = lock.withLock { values.clear() }
}
