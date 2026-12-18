package bd.kmp.network

import bd.kmp.common.network.ConnectivitySource
import io.ktor.client.plugins.HttpRequestTimeoutException
import io.ktor.client.plugins.api.Send
import io.ktor.client.plugins.api.createClientPlugin
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/**
 * Whether the app is offline, for the offline banner: the system has no
 * network, or the last request couldn't reach the server and none has
 * since. Any answer from the server, even an error, means online again.
 */
class NetworkStatus {

    private data class Signals(val systemConnected: Boolean = true, val serverReachable: Boolean = true)

    private val signals = MutableStateFlow(Signals())
    private val _isOffline = MutableStateFlow(false)
    val isOffline: StateFlow<Boolean> = _isOffline.asStateFlow()

    /** Follows the system's network for as long as the caller's scope lives. */
    suspend fun follow(source: ConnectivitySource) {
        source.isConnected().collect { connected ->
            // A network that comes back deserves a fresh try at the server.
            change { Signals(systemConnected = connected, serverReachable = connected || it.serverReachable) }
        }
    }

    fun onServerReplied() = change { it.copy(serverReachable = true) }

    fun onServerUnreachable() = change { it.copy(serverReachable = false) }

    private fun change(block: (Signals) -> Signals) {
        signals.update(block)
        val now = signals.value
        _isOffline.value = !now.systemConnected || !now.serverReachable
    }
}

/** Tells [NetworkStatus] whether each request reached the server. A timeout says nothing. */
internal fun networkStatusPlugin(status: NetworkStatus) = createClientPlugin("NetworkStatus") {
    on(Send) { request ->
        try {
            proceed(request).also { status.onServerReplied() }
        } catch (e: CancellationException) {
            throw e
        } catch (e: HttpStatusException) {
            // The shared validator turns an error answer into this: still an answer.
            status.onServerReplied()
            throw e
        } catch (e: HttpRequestTimeoutException) {
            throw e
        } catch (e: Exception) {
            if (e.asNetworkError() is NetworkError.NoInternet) status.onServerUnreachable()
            throw e
        }
    }
}
