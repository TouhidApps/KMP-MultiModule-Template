package bd.kmp.core.preferences

import bd.kmp.common.config.InstallationId
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

private const val KEY_INSTALLATION_ID = "app.installation_id"

/** Makes this install's id the first time it is asked for, then keeps it in [store]. */
class InstallationIdStore(
    private val store: KeyValueStore,
    private val newId: () -> String = ::randomUuid,
) : InstallationId {

    override fun get(): String =
        store.getString(KEY_INSTALLATION_ID) ?: newId().also { store.putString(KEY_INSTALLATION_ID, it) }
}

@OptIn(ExperimentalUuidApi::class)
private fun randomUuid(): String = Uuid.random().toString()
