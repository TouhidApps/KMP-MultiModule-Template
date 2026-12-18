package bd.kmp.network

import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow

/**
 * Raised after the saved sign-in changed: signed in, signed out, account
 * deleted. Whoever saves or clears tokens calls [notifyChanged] (with
 * `HttpClient.forgetCachedTokens()`); device registration checks in again.
 */
class AccountSignal {

    private val _changes = MutableSharedFlow<Unit>(
        extraBufferCapacity = 1,
        onBufferOverflow = BufferOverflow.DROP_OLDEST,
    )
    val changes: SharedFlow<Unit> = _changes.asSharedFlow()

    fun notifyChanged() {
        _changes.tryEmit(Unit)
    }
}
