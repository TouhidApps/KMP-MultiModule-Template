package bd.kmp.network.telemetry

import bd.kmp.common.analytics.AnalyticsTracker
import bd.kmp.common.config.RemoteConfig
import bd.kmp.common.config.flag
import bd.kmp.core.common.Analytics

/**
 * Counts events on the server's app analytics (`api/v1/app-events`,
 * docs/features/app-analytics.md): only the name, and the screen and element
 * of screen views and clicks; other params go to Firebase only. Queued on
 * the device and sent in batches of 100, never while `app_analytics.collecting`
 * is off or after the server said it is off.
 */
class AppEventSink(
    private val api: TelemetryApi,
    private val app: AppInfo,
    private val remoteConfig: RemoteConfig,
) : Analytics {

    private val queue = BatchQueue<AppEventDto>(maxQueued = MAX_QUEUED, maxBatch = MAX_BATCH)

    override fun logEvent(name: String, params: Map<String, String>) {
        queue.add(
            when (name) {
                AnalyticsTracker.SCREEN_VIEW -> AppEventDto(name, screen = params[AnalyticsTracker.SCREEN_NAME])
                AnalyticsTracker.UI_CLICK -> AppEventDto(
                    name,
                    screen = params[AnalyticsTracker.SCREEN],
                    element = params[AnalyticsTracker.ELEMENT_ID],
                )
                else -> AppEventDto(name)
            },
        )
    }

    suspend fun flush() = queue.flush(allowed = isAllowed()) { events ->
        api.sendEvents(AppEventsRequest(app.platform, app.appVersion, events))
    }

    private fun isAllowed(): Boolean = remoteConfig.values.value.flag(SWITCH, default = true)

    companion object {
        /** The server's public switch (Settings → App analytics), read from remote config. */
        const val SWITCH = "app_analytics.collecting"
        private const val MAX_QUEUED = 500
        private const val MAX_BATCH = 100
    }
}
