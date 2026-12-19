package bd.kmp.network.telemetry

import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class BatchQueueTest {

    private val queue = BatchQueue<Int>(maxQueued = 5, maxBatch = 2)
    private val sent = mutableListOf<List<Int>>()

    private fun answering(answer: UploadAnswer): suspend (List<Int>) -> UploadAnswer = { batch ->
        sent += batch
        answer
    }

    @Test
    fun everythingGoesOutInBatches() = runTest {
        (1..5).forEach(queue::add)
        queue.flush(allowed = true, send = answering(UploadAnswer.Accepted(enabled = true)))
        assertEquals(listOf(listOf(1, 2), listOf(3, 4), listOf(5)), sent)
        assertEquals(0, queue.size)
    }

    @Test
    fun onlyTheNewestAreKept() = runTest {
        (1..8).forEach(queue::add)
        queue.flush(allowed = true, send = answering(UploadAnswer.Accepted(enabled = true)))
        assertEquals(listOf(4, 5, 6, 7, 8), sent.flatten())
    }

    @Test
    fun aFailedCallKeepsTheBatchForNextTime() = runTest {
        (1..3).forEach(queue::add)
        queue.flush(allowed = true, send = answering(UploadAnswer.Failed))
        assertEquals(listOf(listOf(1, 2)), sent, "stops at the first failure")
        assertEquals(3, queue.size)
    }

    @Test
    fun aRefusedBatchIsDropped() = runTest {
        (1..3).forEach(queue::add)
        queue.flush(allowed = true, send = answering(UploadAnswer.Rejected))
        assertEquals(0, queue.size)
    }

    @Test
    fun theServerSayingOffStopsUntilTheNextStart() = runTest {
        (1..3).forEach(queue::add)
        queue.flush(allowed = true, send = answering(UploadAnswer.Accepted(enabled = false)))
        queue.add(9)
        queue.flush(allowed = true, send = answering(UploadAnswer.Accepted(enabled = true)))

        assertEquals(listOf(listOf(1, 2)), sent)
        assertTrue(queue.isStopped)
        assertEquals(0, queue.size)
    }

    @Test
    fun whileTheSwitchIsOffNothingIsSentOrKept() = runTest {
        (1..3).forEach(queue::add)
        queue.flush(allowed = false, send = answering(UploadAnswer.Accepted(enabled = true)))
        assertTrue(sent.isEmpty())
        assertEquals(0, queue.size)
    }
}
