package com.touhidapps.network

import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow

/**
 * Raised when any API call answers 503 with `X-App-Maintenance: 1`, so the
 * app status feature can re-check and show the maintenance screen.
 */
class MaintenanceSignal {

    private val _events = MutableSharedFlow<Unit>(
        extraBufferCapacity = 1,
        onBufferOverflow = BufferOverflow.DROP_OLDEST,
    )
    val events: SharedFlow<Unit> = _events.asSharedFlow()

    fun notifyMaintenance() {
        _events.tryEmit(Unit)
    }

    companion object {
        const val HEADER = "X-App-Maintenance"
    }
}
