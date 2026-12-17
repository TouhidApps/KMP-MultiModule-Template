package bd.kmp.network

import io.ktor.client.plugins.HttpRequestTimeoutException
import io.ktor.util.network.UnresolvedAddressException
import kotlinx.coroutines.CancellationException
import kotlinx.io.IOException
import kotlinx.serialization.SerializationException

/**
 * Runs [apiCall] and turns every failure into a typed [NetworkError], so no
 * exception reaches a ViewModel. Cancellation is rethrown, never swallowed.
 */
suspend inline fun <T> safeApiCall(
    crossinline apiCall: suspend () -> T
): ResultNet<T, NetworkError> {
    return try {
        ResultNet.Success(apiCall())
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        ResultNet.Error(e.asNetworkError())
    }
}

/**
 * The [NetworkError] for a failed call. Features with their own error codes
 * (feature/auth) read [HttpStatusException] first and use this for the rest.
 * Specific types come first: a timeout is also an IOException.
 */
fun Exception.asNetworkError(): NetworkError = when (this) {
    is HttpStatusException -> toNetworkError()
    is ApiEnvelopeException -> NetworkError.ServerError(log = "Envelope error: $code")
    is HttpRequestTimeoutException -> NetworkError.RequestTimeout(log = message.orEmpty())
    is SerializationException -> NetworkError.Serialization(log = message.orEmpty())
    is UnresolvedAddressException -> NetworkError.NoInternet(log = message.orEmpty())
    is IOException -> NetworkError.NoInternet(log = message.orEmpty())
    else -> NetworkError.Unknown(log = stackTraceToString())
}

fun HttpStatusException.toNetworkError(): NetworkError = when {
    isMaintenance -> NetworkError.Maintenance(log = body)
    code == 401 || code == 403 -> NetworkError.Unauthorized(log = body)
    code == 404 -> NetworkError.NotFound(log = body)
    code == 408 -> NetworkError.RequestTimeout(log = body)
    code == 409 -> NetworkError.Conflict(log = body)
    code == 413 -> NetworkError.PayloadTooLarge(log = body)
    code == 429 -> NetworkError.TooManyRequests(log = body)
    code in 500..599 -> NetworkError.ServerError(log = body)
    else -> NetworkError.Unknown(log = "HTTP $code: $body")
}
