package bd.kmp.security

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class InMemorySecureStorageTest {

    @Test
    fun keepsReplacesAndForgetsValues() = runTest {
        val storage = InMemorySecureStorage()

        storage.put("a", "1")
        storage.put("a", "2")
        storage.put("b", "3")
        assertEquals("2", storage.get("a"))

        storage.remove("a")
        assertNull(storage.get("a"))
        assertEquals("3", storage.get("b"))

        storage.clear()
        assertNull(storage.get("b"))
    }
}
