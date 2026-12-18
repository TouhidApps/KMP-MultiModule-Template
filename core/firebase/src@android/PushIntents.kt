package bd.kmp.core.firebase

import android.content.Intent

/** Carries a push's data keys on the intent a tap opens. */
object PushIntents {
    const val PUSH_ID = "push_id"
    private val KEYS = listOf(PUSH_ID, "type", "title", "body", "image", "target", "params", "url")
    private const val PREFIX = "bd.kmp.push."

    internal fun put(intent: Intent, data: Map<String, String>) {
        KEYS.forEach { key -> data[key]?.let { intent.putExtra(PREFIX + key, it) } }
    }

    /** The tapped push's data, or null when [intent] didn't come from one. */
    fun dataFrom(intent: Intent?): Map<String, String>? {
        val extras = intent?.extras ?: return null
        if (extras.getString(PREFIX + PUSH_ID) == null) return null
        return KEYS.mapNotNull { key -> extras.getString(PREFIX + key)?.let { key to it } }.toMap()
    }
}
