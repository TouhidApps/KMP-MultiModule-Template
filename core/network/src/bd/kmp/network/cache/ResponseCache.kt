package bd.kmp.network.cache

import kotlinx.serialization.Serializable

/** A saved answer: the envelope as text, its `ETag` and when it was last checked. */
@Serializable
data class CachedResponse(val body: String, val etag: String?, val savedAtMillis: Long)

/**
 * Where saved answers live. Only public content goes here: the app binds it
 * to plain preferences (app/shared), which must never hold personal data.
 */
interface ResponseCache {
    fun read(key: String): CachedResponse?
    fun write(key: String, response: CachedResponse)
}

/** For tests and previews. */
class InMemoryResponseCache : ResponseCache {
    private val saved = mutableMapOf<String, CachedResponse>()
    override fun read(key: String): CachedResponse? = saved[key]
    override fun write(key: String, response: CachedResponse) {
        saved[key] = response
    }
}
