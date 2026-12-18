package bd.kmp.common.push

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * The data of a push the user tapped in the tray, handed from the platform
 * (Android's MainActivity) to the app. It stays [pending] until the app has
 * handled it, so a tap that starts the app is not lost before the UI is up.
 */
class PushTaps {

    private val _pending = MutableStateFlow<Map<String, String>?>(null)
    val pending: StateFlow<Map<String, String>?> = _pending.asStateFlow()

    fun tapped(data: Map<String, String>) {
        _pending.value = data
    }

    /** Clears [data] unless a newer tap replaced it meanwhile. */
    fun consume(data: Map<String, String>) {
        _pending.compareAndSet(data, null)
    }
}
