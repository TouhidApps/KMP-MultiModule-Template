package bd.kmp.network.device

import bd.kmp.common.config.InstallationId
import bd.kmp.common.device.PushTokenSource
import bd.kmp.common.logging.AppLogger
import bd.kmp.common.logging.NoOpLogger
import bd.kmp.common.platform.DeviceDetails
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.requireData
import bd.kmp.network.safeApiCall
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.launch

private const val TAG = "Devices"

/** This build, as the server records it. */
data class DeviceApp(
    val platform: String,
    val appVersion: String,
    val build: Int,
    /** UAT or debug: the server sends this device test pushes. */
    val testBuild: Boolean,
)

/** The server's answer to a check-in. */
data class DeviceStatus(val signedIn: Boolean, val pushEnabled: Boolean, val testDevice: Boolean)

/**
 * Tells the server about this install (docs/features/devices.md): on start,
 * when the push token changes, and when the account changes. A check-in is
 * cheap and idempotent; one that fails is simply sent again next time.
 */
class DeviceRegistration(
    private val api: DeviceApi,
    private val app: DeviceApp,
    private val installationId: InstallationId,
    private val details: () -> DeviceDetails,
    /** The app's language code ("en", "bn"), for the texts of pushes. */
    private val language: () -> String,
    private val pushTokens: PushTokenSource,
    private val accountChanges: Flow<Unit>,
    private val scope: CoroutineScope,
    private val logger: AppLogger = NoOpLogger,
) {
    private var job: Job? = null

    /** Starts checking in for the life of [scope]. Calling it again does nothing. */
    fun start() {
        if (job != null) return
        job = scope.launch {
            pushTokens.tokens.distinctUntilChanged()
                .combine(accountChanges.onStart { emit(Unit) }) { token, _ -> token }
                // A newer reason to check in replaces one still in flight.
                .collectLatest { token -> checkIn(token) }
        }
    }

    suspend fun checkIn(pushToken: String?): ResultNet<DeviceStatus, NetworkError> {
        val device = details()
        val result = safeApiCall {
            val dto = api.checkIn(
                DeviceCheckInDto(
                    installationId = installationId.get(),
                    platform = app.platform,
                    appVersion = app.appVersion,
                    build = app.build,
                    osVersion = device.osVersion,
                    model = device.model,
                    locale = language(),
                    pushToken = pushToken,
                    testBuild = app.testBuild,
                ),
            ).requireData()
            DeviceStatus(signedIn = dto.signedIn, pushEnabled = dto.pushEnabled, testDevice = dto.testDevice)
        }
        if (result is ResultNet.Error) logFailure(result.error)
        return result
    }

    /** Only a bug (a bad answer, something unexpected) is reported; no connection and the like are not. */
    private fun logFailure(error: NetworkError) {
        val message = "Check-in failed: ${error.errMessage}"
        when (error) {
            is NetworkError.Serialization, is NetworkError.Unknown -> logger.error(TAG, message)
            else -> logger.warn(TAG, message)
        }
    }
}
