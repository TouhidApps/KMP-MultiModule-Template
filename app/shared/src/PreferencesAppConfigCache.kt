package bd.kmp.app

import bd.kmp.core.preferences.KeyValueStore
import bd.kmp.network.config.AppConfigCache
import bd.kmp.network.config.CachedAppConfig

/**
 * Keeps the last remote config in plain preferences (it holds no secrets).
 * It lives here because core/network and core/preferences never depend on each other.
 */
class PreferencesAppConfigCache(private val store: KeyValueStore) : AppConfigCache {

    override fun load(): CachedAppConfig? =
        store.getString(BODY)?.let { CachedAppConfig(etag = store.getString(ETAG), body = it) }

    override fun save(config: CachedAppConfig) {
        store.putString(BODY, config.body)
        val etag = config.etag
        if (etag == null) store.remove(ETAG) else store.putString(ETAG, etag)
    }

    private companion object {
        const val BODY = "app_config.body"
        const val ETAG = "app_config.etag"
    }
}
