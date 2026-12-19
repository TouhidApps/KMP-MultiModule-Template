package bd.kmp.common.network

import kotlin.js.ExperimentalWasmJsInterop
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.distinctUntilChanged

/** `navigator.onLine` and the window's `online` / `offline` events. */
class BrowserConnectivity : ConnectivitySource {

    override fun isConnected(): Flow<Boolean> = callbackFlow {
        trySend(navigatorOnLine())
        val stop = listenOnline { online -> trySend(online) }
        awaitClose { stop() }
    }.distinctUntilChanged()
}

@OptIn(ExperimentalWasmJsInterop::class)
private fun navigatorOnLine(): Boolean = js("navigator.onLine")

/** Returns a function that removes both listeners. */
@OptIn(ExperimentalWasmJsInterop::class)
private fun listenOnline(onChange: (Boolean) -> Unit): () -> Unit = js(
    """{
        const online = () => onChange(true);
        const offline = () => onChange(false);
        window.addEventListener('online', online);
        window.addEventListener('offline', offline);
        return () => {
            window.removeEventListener('online', online);
            window.removeEventListener('offline', offline);
        };
    }""",
)
