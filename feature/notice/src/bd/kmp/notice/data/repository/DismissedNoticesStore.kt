package bd.kmp.notice.data.repository

import bd.kmp.core.preferences.KeyValueStore
import bd.kmp.notice.domain.repository.DismissedNotices

private const val KEY = "notices.dismissed"
private const val SEPARATOR = ","

/** Closed notice ids, newest last; only the last [MAX_KEPT] are kept (old notices have ended). */
class DismissedNoticesStore(private val store: KeyValueStore) : DismissedNotices {

    override fun ids(): Set<String> = read().toSet()

    override fun dismiss(id: String) {
        val ids = (read() - id + id).takeLast(MAX_KEPT)
        store.putString(KEY, ids.joinToString(SEPARATOR))
    }

    private fun read(): List<String> =
        store.getString(KEY)?.split(SEPARATOR)?.filter { it.isNotBlank() }.orEmpty()

    companion object {
        const val MAX_KEPT = 100
    }
}
