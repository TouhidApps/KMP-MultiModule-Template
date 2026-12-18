package bd.kmp.core.preferences

import kotlin.test.Test
import kotlin.test.assertEquals

class InstallationIdStoreTest {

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
    fun createsTheIdOnceAndKeepsIt() {
        val store = MemoryStore()
        var made = 0
        val ids = InstallationIdStore(store) { "id-${++made}" }

        assertEquals("id-1", ids.get())
        assertEquals("id-1", ids.get())
        assertEquals("id-1", InstallationIdStore(store) { "other" }.get())
        assertEquals(1, made)
    }

    @Test
    fun theDefaultIdIsAUuid() {
        val id = InstallationIdStore(MemoryStore()).get()
        val uuid = Regex("^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$")
        assertEquals(true, uuid.matches(id), id)
    }
}
