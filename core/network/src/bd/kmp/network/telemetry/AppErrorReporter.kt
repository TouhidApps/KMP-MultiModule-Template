package bd.kmp.network.telemetry

import bd.kmp.common.config.RemoteConfig
import bd.kmp.common.config.flag
import bd.kmp.common.logging.ErrorReporter
import bd.kmp.common.logging.LogRedactor
import bd.kmp.network.appJson
import kotlinx.serialization.SerializationException
import kotlin.time.Clock
import kotlin.time.ExperimentalTime

/** Keeps one crash across the restart: written on the crashing thread, sent at the next start. */
interface PendingCrashStore {
    fun save(report: String)
    fun take(): String?
}

/**
 * Sends the app's errors to `api/v1/app-errors` (docs/features/app-errors.md):
 * queued on the device, masked, sent in batches of 20, never while the
 * `app_errors.reporting` switch is off or after the server said it is off.
 */
class AppErrorReporter(
    private val api: TelemetryApi,
    private val app: AppInfo,
    private val remoteConfig: RemoteConfig,
    private val crashes: PendingCrashStore,
    private val currentScreen: () -> String?,
    private val now: () -> String = ::utcNow,
) : ErrorReporter {

    private val queue = BatchQueue<AppErrorDto>(maxQueued = MAX_QUEUED, maxBatch = MAX_BATCH)

    init {
        crashes.take()?.let { saved ->
            try {
                queue.add(appJson.decodeFromString<AppErrorDto>(saved))
            } catch (e: SerializationException) {
                // Written by an older app version: nothing to send.
            } catch (e: IllegalArgumentException) {
                // Same as above.
            }
        }
    }

    override fun report(tag: String, message: String, throwable: Throwable?) {
        queue.add(dto(tag, message, throwable, fatal = false))
    }

    /** For the crash handler: saves the crash to send it, as fatal, at the next start. */
    fun saveCrash(throwable: Throwable) {
        crashes.save(appJson.encodeToString(dto(CRASH_TAG, throwable.message.orEmpty(), throwable, fatal = true)))
    }

    suspend fun flush() = queue.flush(allowed = isAllowed(), send = api::sendErrors)

    private fun isAllowed(): Boolean = remoteConfig.values.value.flag(SWITCH, default = true)

    private fun dto(tag: String, message: String, throwable: Throwable?, fatal: Boolean) = AppErrorDto(
        platform = app.platform,
        appVersion = app.appVersion,
        build = app.build,
        osVersion = app.osVersion,
        model = app.model,
        occurredAt = now(),
        fatal = fatal,
        tag = tag.take(MAX_TAG_CHARS),
        message = LogRedactor.redact(message).take(MAX_MESSAGE_CHARS).ifBlank { null },
        exceptionClass = throwable?.let { it::class.simpleName },
        stackTrace = throwable?.stackTraceToString()?.let(LogRedactor::redact)?.take(MAX_STACK_TRACE_CHARS),
        screen = currentScreen(),
    )

    companion object {
        /** The server's public switch (Settings → App errors), read from remote config. */
        const val SWITCH = "app_errors.reporting"
        const val CRASH_TAG = "crash"
        const val MAX_STACK_TRACE_CHARS = 8_000
        private const val MAX_MESSAGE_CHARS = 1_000
        private const val MAX_TAG_CHARS = 80
        private const val MAX_QUEUED = 50
        private const val MAX_BATCH = 20
    }
}

@OptIn(ExperimentalTime::class)
private fun utcNow(): String = Clock.System.now().toString()
