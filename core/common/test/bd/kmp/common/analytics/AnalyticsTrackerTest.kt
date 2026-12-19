package bd.kmp.common.analytics

import bd.kmp.core.common.Analytics
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class AnalyticsTrackerTest {

    private class Sink : Analytics {
        val events = mutableListOf<Pair<String, Map<String, String>>>()
        override fun logEvent(name: String, params: Map<String, String>) {
            events += name to params
        }
    }

    private val first = Sink()
    private val second = Sink()
    private val tracker = AnalyticsTracker(listOf(first, second))

    @Test
    fun everySinkGetsTheEvent() {
        tracker.track("profile_saved", mapOf("fields_changed" to "2"))
        assertEquals(listOf("profile_saved" to mapOf("fields_changed" to "2")), first.events)
        assertEquals(first.events, second.events)
    }

    @Test
    fun screenViewsAndClicksUseTheSharedNamesAndRememberTheScreen() {
        tracker.screenView("profile")
        tracker.click("save_button")

        assertEquals(
            listOf(
                "screen_view" to mapOf("screen_name" to "profile"),
                "ui_click" to mapOf("screen" to "profile", "element_id" to "save_button"),
            ),
            first.events,
        )
        assertEquals("profile", tracker.currentScreen)
    }

    @Test
    fun badNamesAndPersonalParamsAreDropped() {
        tracker.track("Profile Saved")
        tracker.track("firebase_thing")
        tracker.track("x".repeat(41))
        tracker.track("signed_up", mapOf("email" to "sam@example.com"))
        assertTrue(first.events.isEmpty())
    }

    @Test
    fun valuesAreMaskedAndCut() {
        tracker.track("search_done", mapOf("note" to "from sam@example.com", "long" to "y".repeat(150)))
        val params = first.events.single().second
        assertEquals("from ***", params["note"])
        assertEquals(100, params["long"]?.length)
    }

    @Test
    fun aRepeatedScreenIsCountedOnce() {
        tracker.screenView("home")
        tracker.screenView("home")
        assertEquals(1, first.events.size)
    }
}
