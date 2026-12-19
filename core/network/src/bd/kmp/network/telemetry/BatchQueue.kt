package bd.kmp.network.telemetry

import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/** How the server took a batch. */
sealed interface UploadAnswer {
    /** `202`. [enabled] false: collecting is off, send nothing more until the next start. */
    data class Accepted(val enabled: Boolean) : UploadAnswer

    /** `400`, `422`, `429`, `413`: sending it again won't help, so it is dropped. */
    data object Rejected : UploadAnswer

    /** No connection or a server error: kept for the next try. */
    data object Failed : UploadAnswer
}

/**
 * Items waiting on the device, at most [maxQueued] (the oldest go first),
 * sent [maxBatch] at a time. [add] never blocks and works from any thread.
 */
class BatchQueue<T>(private val maxQueued: Int, private val maxBatch: Int) {

    private val incoming = Channel<T>(capacity = maxQueued, onBufferOverflow = BufferOverflow.DROP_OLDEST)
    private val waiting = ArrayDeque<T>()
    private val lock = Mutex()

    var isStopped: Boolean = false
        private set

    /** Waiting items, counting those not yet moved into the queue. */
    val size: Int
        get() {
            drainIncoming()
            return waiting.size
        }

    fun add(item: T) {
        if (!isStopped) incoming.trySend(item)
    }

    /** Sends everything waiting, batch by batch; [allowed] false drops it all unsent. */
    suspend fun flush(allowed: Boolean, send: suspend (List<T>) -> UploadAnswer) = lock.withLock {
        drainIncoming()
        while (waiting.isNotEmpty()) {
            if (isStopped || !allowed) {
                waiting.clear()
                return@withLock
            }
            val batch = waiting.take(maxBatch)
            when (val answer = send(batch)) {
                is UploadAnswer.Accepted -> {
                    repeat(batch.size) { waiting.removeFirst() }
                    if (!answer.enabled) isStopped = true
                }
                UploadAnswer.Rejected -> repeat(batch.size) { waiting.removeFirst() }
                UploadAnswer.Failed -> return@withLock
            }
        }
    }

    private fun drainIncoming() {
        while (true) {
            val item = incoming.tryReceive().getOrNull() ?: break
            waiting.addLast(item)
            if (waiting.size > maxQueued) waiting.removeFirst()
        }
    }
}
