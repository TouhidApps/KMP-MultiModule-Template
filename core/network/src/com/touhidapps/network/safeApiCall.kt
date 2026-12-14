package com.touhidapps.network

import io.ktor.client.plugins.HttpRequestTimeoutException
import io.ktor.util.network.UnresolvedAddressException
import kotlinx.coroutines.CancellationException
import kotlinx.io.IOException
import kotlinx.serialization.SerializationException

/**
 * Runs [apiCall] and turns every failure into a typed [NetworkError], so no
 * exception reaches a ViewModel. Cancellation is rethrown, never swallowed.
 * The order of the catch blocks matters: specific types come first.
 */
suspend inline fun <T> safeApiCall(
    crossinline apiCall: suspend () -> T
): ResultNet<T, NetworkError> {
    return try {
        ResultNet.Success(apiCall())
    } catch (e: CancellationException) {
        throw e
    } catch (e: HttpStatusException) {
        ResultNet.Error(e.toNetworkError())
    } catch (e: ApiEnvelopeException) {
        ResultNet.Error(NetworkError.ServerError(log = "Envelope error: ${e.code}"))
    } catch (e: HttpRequestTimeoutException) {
        ResultNet.Error(NetworkError.RequestTimeout(log = e.message.orEmpty()))
    } catch (e: SerializationException) {
        ResultNet.Error(NetworkError.Serialization(log = e.message.orEmpty()))
    } catch (e: UnresolvedAddressException) {
        ResultNet.Error(NetworkError.NoInternet(log = e.message.orEmpty()))
    } catch (e: IOException) {
        ResultNet.Error(NetworkError.NoInternet(log = e.message.orEmpty()))
    } catch (e: Exception) {
        ResultNet.Error(NetworkError.Unknown(log = e.stackTraceToString()))
    }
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
