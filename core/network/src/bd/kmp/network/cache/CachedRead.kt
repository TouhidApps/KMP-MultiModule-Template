package bd.kmp.network.cache

import bd.kmp.network.ApiEnvelopeException
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.safeApiCall
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlin.time.Clock
import kotlin.time.ExperimentalTime

/** A saved answer, decoded. */
data class Saved<T>(val data: T, val savedAtMillis: Long)

/**
 * One read API with its last answer kept (stale-while-revalidate): [saved]
 * gives it at once, [refresh] asks again with its `ETag`. A `304` keeps it,
 * a new answer replaces it, a failure leaves it alone.
 *
 * [key] must include whatever changes the answer (language, platform...).
 * [maxAgeMillis]: older saved answers aren't shown (null: no limit).
 */
class CachedRead<T>(
    private val cache: ResponseCache,
    private val key: () -> String,
    private val decode: (String) -> T,
    private val maxAgeMillis: Long? = null,
    private val now: () -> Long = ::epochMillis,
) {

    fun saved(): Saved<T>? {
        val entry = cache.read(key()) ?: return null
        if (maxAgeMillis != null && now() - entry.savedAtMillis > maxAgeMillis) return null
        return decodeOrNull(entry.body)?.let { Saved(it, entry.savedAtMillis) }
    }

    suspend fun refresh(call: suspend (etag: String?) -> HttpFetch): ResultNet<T, NetworkError> = safeApiCall {
        val key = key()
        val entry = cache.read(key)
        val usable = entry?.let { decodeOrNull(it.body) }
        // Only ask for a 304 when the saved answer can still be read.
        when (val answer = call(if (usable != null) entry.etag else null)) {
            HttpFetch.NotModified -> {
                checkNotNull(usable) { "304 without a saved answer" }
                cache.write(key, entry.copy(savedAtMillis = now()))
                usable
            }
            is HttpFetch.Fresh -> decode(answer.body).also {
                if (answer.body.length <= MAX_SAVED_CHARS) {
                    cache.write(key, CachedResponse(answer.body, answer.etag, now()))
                }
            }
        }
    }

    private fun decodeOrNull(body: String): T? = try {
        decode(body)
    } catch (e: IllegalArgumentException) {
        // An answer saved by an older app version, or a broken one: as if none.
        null
    } catch (e: IllegalStateException) {
        null
    } catch (e: ApiEnvelopeException) {
        null
    }

    companion object {
        /** Bigger answers are used but not saved, so preferences stay small. */
        const val MAX_SAVED_CHARS = 256 * 1024
    }
}

/** The saved answer first (when there is one), then the server's. */
fun <T> savedThenFresh(
    saved: () -> T?,
    fresh: suspend () -> ResultNet<T, NetworkError>,
): Flow<ResultNet<T, NetworkError>> = flow {
    saved()?.let { emit(ResultNet.Success(it)) }
    emit(fresh())
}

@OptIn(ExperimentalTime::class)
private fun epochMillis(): Long = Clock.System.now().toEpochMilliseconds()
