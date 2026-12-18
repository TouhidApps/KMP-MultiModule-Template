package bd.kmp.notification.data.repository

import bd.kmp.common.config.InstallationId
import bd.kmp.common.push.PushEvent
import bd.kmp.common.push.PushEventReporter
import bd.kmp.network.ResultNet
import bd.kmp.network.safeApiCall
import bd.kmp.notification.data.api.PushEventsApi
import bd.kmp.notification.data.dto.PushEventDto
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlin.time.Clock

private const val BATCH = 50
private const val MAX_QUEUED = 200

/**
 * Queues push events and sends them in batches of at most 50
 * (`POST api/v1/push/events`). Events of a failed call stay queued and go
 * with the next report; the server counts each one once, so a repeat is safe.
 * The queue lives in memory: events of a call that fails just before the app
 * is closed are lost.
 */
class PushEventSender(
    private val api: PushEventsApi,
    private val installationId: InstallationId,
    private val scope: CoroutineScope,
    private val clock: Clock = Clock.System,
) : PushEventReporter {

    /** One sender at a time; the queue itself is updated atomically. */
    private val sending = Mutex()
    private val queue = MutableStateFlow<List<PushEventDto>>(emptyList())

    override fun report(pushId: String, event: PushEvent) {
        val dto = PushEventDto(pushId = pushId, event = event.key, occurredAt = clock.now().toString())
        queue.update { (it + dto).takeLast(MAX_QUEUED) }
        scope.launch { flush() }
    }

    private suspend fun flush() = sending.withLock {
        while (true) {
            val batch = queue.value.take(BATCH)
            if (batch.isEmpty()) break
            val sent = safeApiCall { api.send(installationId.get(), batch) }
            if (sent is ResultNet.Error) break
            queue.update { it.drop(batch.size) }
        }
    }
}
