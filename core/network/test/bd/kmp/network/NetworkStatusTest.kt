package bd.kmp.network

import bd.kmp.common.network.ConnectivitySource
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.get
import io.ktor.http.HttpStatusCode
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

@OptIn(ExperimentalCoroutinesApi::class)
class NetworkStatusTest {

    private val status = NetworkStatus()

    @Test
    fun onlineUntilToldOtherwise() {
        assertFalse(status.isOffline.value)
    }

    @Test
    fun theSystemSayingNoNetworkMeansOffline() = runTest {
        val connected = MutableStateFlow(true)
        backgroundScope.launch { status.follow(ConnectivitySource { connected }) }
        runCurrent()

        connected.value = false
        runCurrent()
        assertTrue(status.isOffline.value)

        connected.value = true
        runCurrent()
        assertFalse(status.isOffline.value)
    }

    @Test
    fun aRequestThatCanNotReachTheServerMeansOfflineUntilOneDoes() = runTest {
        var reachable = false
        val client = createHttpClient(
            NetworkConfig("https://test.local/", isDebug = false, maxRetries = 0),
            networkStatus = status,
            engine = MockEngine {
                if (!reachable) throw kotlinx.io.IOException("no route")
                respond("", HttpStatusCode.InternalServerError)
            },
        )

        runCatching { client.get("api/v1/x") }
        assertTrue(status.isOffline.value)

        reachable = true
        runCatching { client.get("api/v1/x") }
        assertFalse(status.isOffline.value, "any answer, even an error, means the server is reachable")
    }

    @Test
    fun theNetworkComingBackClearsAnUnreachableServer() = runTest {
        val connected = MutableStateFlow(false)
        backgroundScope.launch { status.follow(ConnectivitySource { connected }) }
        status.onServerUnreachable()
        runCurrent()

        connected.value = true
        runCurrent()

        assertFalse(status.isOffline.value)
    }
}
