package bd.kmp.network.config

/** The last good response, so the app starts with it and keeps it offline. */
data class CachedAppConfig(val etag: String?, val body: String)

/** Stored in plain preferences: the config holds no secrets. Bound in app/shared. */
interface AppConfigCache {
    fun load(): CachedAppConfig?
    fun save(config: CachedAppConfig)
}
