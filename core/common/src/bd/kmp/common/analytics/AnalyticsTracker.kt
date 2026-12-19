package bd.kmp.common.analytics

import bd.kmp.common.logging.LogRedactor
import bd.kmp.core.common.Analytics

/**
 * The one way to log analytics: checks names, drops personal params, masks
 * and cuts values, then hands each event to every sink (Firebase, the
 * server's app analytics). Keeps [currentScreen] for error reports.
 */
class AnalyticsTracker(private val sinks: List<Analytics>) {

    var currentScreen: String? = null
        private set

    fun track(name: String, params: Map<String, String> = emptyMap()) {
        if (!isValidName(name)) return
        if (params.keys.any { !isValidName(it) || it in PERSONAL_KEYS }) return
        val clean = params.mapValues { (_, value) -> LogRedactor.redact(value).take(MAX_VALUE_LENGTH) }
        sinks.forEach { it.logEvent(name, clean) }
    }

    /** Once per screen change; the same screen twice in a row counts once. */
    fun screenView(screen: String) {
        if (screen == currentScreen) return
        currentScreen = screen
        track(SCREEN_VIEW, mapOf(SCREEN_NAME to screen))
    }

    /** A tap on [element] (snake_case, never the label) of the current screen. */
    fun click(element: String) {
        track(UI_CLICK, mapOf(SCREEN to (currentScreen ?: UNKNOWN_SCREEN), ELEMENT_ID to element))
    }

    private fun isValidName(name: String): Boolean =
        NAME.matches(name) && RESERVED_PREFIXES.none { name.startsWith(it) }

    companion object {
        const val SCREEN_VIEW = "screen_view"
        const val UI_CLICK = "ui_click"
        const val SCREEN_NAME = "screen_name"
        const val SCREEN = "screen"
        const val ELEMENT_ID = "element_id"
        private const val UNKNOWN_SCREEN = "unknown"
        private const val MAX_VALUE_LENGTH = 100
        private val NAME = Regex("^[a-z][a-z0-9_]{0,39}$")
        private val RESERVED_PREFIXES = listOf("firebase_", "google_", "ga_")
        private val PERSONAL_KEYS = setOf(
            "email", "phone", "name", "full_name", "address", "password", "token", "otp", "card_number",
        )
    }
}
