package bd.kmp.network.telemetry

import kotlinx.coroutines.delay
import kotlin.time.Duration
import kotlin.time.Duration.Companion.minutes

/** Sends queued errors and events about once a minute, and when asked (the app goes to the background). */
class TelemetryUploader(
    private val errors: AppErrorReporter,
    private val events: AppEventSink,
    private val interval: Duration = 1.minutes,
) {

    /** Runs for as long as the caller's scope lives. */
    suspend fun run() {
        while (true) {
            delay(interval)
            flushNow()
        }
    }

    suspend fun flushNow() {
        errors.flush()
        events.flush()
    }
}
