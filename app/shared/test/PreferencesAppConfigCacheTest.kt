package bd.kmp.app

import bd.kmp.core.preferences.KeyValueStore
import bd.kmp.network.config.CachedAppConfig
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class PreferencesAppConfigCacheTest {

    private class MemoryStore : KeyValueStore {
        val values = mutableMapOf<String, String>()
        override fun getString(key: String) = values[key]
        override fun putString(key: String, value: String) {
            values[key] = value
        }
        override fun remove(key: String) {
            values.remove(key)
        }
    }

    @Test
    fun keepsTheBodyAndItsTag() {
        val cache = PreferencesAppConfigCache(MemoryStore())
        assertNull(cache.load())

        cache.save(CachedAppConfig(etag = "\"t1\"", body = "{}"))
        assertEquals(CachedAppConfig("\"t1\"", "{}"), cache.load())

        cache.save(CachedAppConfig(etag = null, body = "{\"data\":{}}"))
        assertEquals(CachedAppConfig(null, "{\"data\":{}}"), cache.load())
    }
}
