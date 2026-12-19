package bd.kmp.app

import bd.kmp.core.preferences.InMemoryKeyValueStore
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class PreferencesPendingCrashStoreTest {

    @Test
    fun aSavedCrashIsTakenOnce() {
        val store = InMemoryKeyValueStore()
        PreferencesPendingCrashStore(store).save("{\"tag\":\"crash\"}")

        val nextStart = PreferencesPendingCrashStore(store)
        assertEquals("{\"tag\":\"crash\"}", nextStart.take())
        assertNull(nextStart.take())
    }
}
