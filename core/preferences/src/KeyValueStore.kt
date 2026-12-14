package com.touhidapps.kmp.core.preferences

import com.touhidapps.preferences.AppSettings

/**
 * Plain non-sensitive key/value storage for feature data layers (caches,
 * snooze and dismiss flags). Never store tokens, passwords or PII here.
 */
interface KeyValueStore {
    fun getString(key: String): String?
    fun putString(key: String, value: String)
    fun remove(key: String)
}

/** Backed by the same [AppSettings] store as [AppPreferencesImpl]. */
class SettingsKeyValueStore : KeyValueStore {
    override fun getString(key: String): String? =
        if (AppSettings.hasKey(key)) AppSettings.getString(key) else null

    override fun putString(key: String, value: String) = AppSettings.putString(key, value)

    override fun remove(key: String) = AppSettings.remove(key)
}

/** In-memory store for tests and previews. */
class InMemoryKeyValueStore : KeyValueStore {
    private val values = mutableMapOf<String, String>()
    override fun getString(key: String): String? = values[key]
    override fun putString(key: String, value: String) {
        values[key] = value
    }
    override fun remove(key: String) {
        values.remove(key)
    }
}
