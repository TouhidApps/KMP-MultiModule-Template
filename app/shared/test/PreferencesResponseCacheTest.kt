package bd.kmp.app

import bd.kmp.core.preferences.InMemoryKeyValueStore
import bd.kmp.network.cache.CachedResponse
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class PreferencesResponseCacheTest {

    @Test
    fun keepsEachAnswerUnderItsKey() {
        val store = InMemoryKeyValueStore()
        val cache = PreferencesResponseCache(store)
        assertNull(cache.read("faqs:en"))

        cache.write("faqs:en", CachedResponse("{\"a\":1}", "\"t1\"", 42L))
        cache.write("faqs:bn", CachedResponse("{}", null, 7L))

        assertEquals(CachedResponse("{\"a\":1}", "\"t1\"", 42L), PreferencesResponseCache(store).read("faqs:en"))
        assertEquals(CachedResponse("{}", null, 7L), cache.read("faqs:bn"))
    }

    @Test
    fun aNewAnswerWithoutATagForgetsTheOldTag() {
        val cache = PreferencesResponseCache(InMemoryKeyValueStore())
        cache.write("k", CachedResponse("a", "\"t1\"", 1L))
        cache.write("k", CachedResponse("b", null, 2L))
        assertEquals(CachedResponse("b", null, 2L), cache.read("k"))
    }

    @Test
    fun aHalfWrittenEntryIsIgnored() {
        val store = InMemoryKeyValueStore()
        store.putString("http_cache.k.body", "a")
        assertNull(PreferencesResponseCache(store).read("k"))
    }
}
