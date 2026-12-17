package bd.kmp.network

import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow

/**
 * Raised when the server refuses the refresh token (spent, revoked, expired
 * or the user suspended): the tokens are gone and the user must sign in
 * again. One app-level observer shows sign-in; features don't watch it.
 */
class SessionSignal {

    private val _signedOut = MutableSharedFlow<Unit>(
        extraBufferCapacity = 1,
        onBufferOverflow = BufferOverflow.DROP_OLDEST,
    )
    val signedOut: SharedFlow<Unit> = _signedOut.asSharedFlow()

    fun notifySignedOut() {
        _signedOut.tryEmit(Unit)
    }
}
