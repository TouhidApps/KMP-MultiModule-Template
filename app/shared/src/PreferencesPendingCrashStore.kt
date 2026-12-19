package bd.kmp.app

import bd.kmp.core.preferences.KeyValueStore
import bd.kmp.network.telemetry.PendingCrashStore

/** The last crash (masked, no user data) in plain preferences, until the next start sends it. */
class PreferencesPendingCrashStore(private val store: KeyValueStore) : PendingCrashStore {

    override fun save(report: String) = store.putString(KEY, report)

    override fun take(): String? = store.getString(KEY)?.also { store.remove(KEY) }

    private companion object {
        const val KEY = "telemetry.pending_crash"
    }
}
