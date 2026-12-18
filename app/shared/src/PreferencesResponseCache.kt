package bd.kmp.app

import bd.kmp.core.preferences.KeyValueStore
import bd.kmp.network.cache.CachedResponse
import bd.kmp.network.cache.ResponseCache

/**
 * Saved answers of public read APIs (notices, banners, FAQs) in plain
 * preferences. Never bind anything personal to it. It lives here because
 * core/network and core/preferences never depend on each other.
 */
class PreferencesResponseCache(private val store: KeyValueStore) : ResponseCache {

    override fun read(key: String): CachedResponse? {
        val body = store.getString(key.part(BODY)) ?: return null
        val savedAt = store.getString(key.part(SAVED_AT))?.toLongOrNull() ?: return null
        return CachedResponse(body, store.getString(key.part(ETAG)), savedAt)
    }

    override fun write(key: String, response: CachedResponse) {
        store.putString(key.part(BODY), response.body)
        val etag = response.etag
        if (etag == null) store.remove(key.part(ETAG)) else store.putString(key.part(ETAG), etag)
        // Written last: an entry without it is half-written and ignored.
        store.putString(key.part(SAVED_AT), response.savedAtMillis.toString())
    }

    private fun String.part(name: String) = "$PREFIX$this.$name"

    private companion object {
        const val PREFIX = "http_cache."
        const val BODY = "body"
        const val ETAG = "etag"
        const val SAVED_AT = "saved_at"
    }
}
