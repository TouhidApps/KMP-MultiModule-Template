package bd.kmp.common.network

import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flowOf

/**
 * What the operating system says about the network: true while there is one.
 * Each platform app binds its own; it says nothing about whether our server
 * answers (`NetworkStatus` in core/network adds that).
 */
fun interface ConnectivitySource {
    fun isConnected(): Flow<Boolean>
}

/** For a platform that can't tell (desktop): always connected; failed requests still count. */
val AlwaysConnected = ConnectivitySource { flowOf(true) }
