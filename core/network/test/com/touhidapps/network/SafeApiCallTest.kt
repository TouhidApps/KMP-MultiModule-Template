package com.touhidapps.network

import com.touhidapps.common.error.UiError
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.test.runTest
import kotlinx.io.IOException
import kotlinx.serialization.SerializationException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertIs

class SafeApiCallTest {

    private suspend fun errorOf(block: suspend () -> Unit): NetworkError {
        val result = safeApiCall { block() }
        return assertIs<ResultNet.Error<NetworkError>>(result).error
    }

    @Test
    fun successIsWrapped() = runTest {
        assertEquals(ResultNet.Success(42), safeApiCall { 42 })
    }

    @Test
    fun cancellationIsRethrownNotSwallowed() = runTest {
        assertFailsWith<CancellationException> {
            safeApiCall { throw CancellationException("cancelled") }
        }
    }

    @Test
    fun httpStatusCodesMapToTypedErrors() = runTest {
        assertIs<NetworkError.Unauthorized>(errorOf { throw HttpStatusException(401, "") })
        assertIs<NetworkError.Unauthorized>(errorOf { throw HttpStatusException(403, "") })
        assertIs<NetworkError.NotFound>(errorOf { throw HttpStatusException(404, "") })
        assertIs<NetworkError.RequestTimeout>(errorOf { throw HttpStatusException(408, "") })
        assertIs<NetworkError.Conflict>(errorOf { throw HttpStatusException(409, "") })
        assertIs<NetworkError.PayloadTooLarge>(errorOf { throw HttpStatusException(413, "") })
        assertIs<NetworkError.TooManyRequests>(errorOf { throw HttpStatusException(429, "") })
        assertIs<NetworkError.ServerError>(errorOf { throw HttpStatusException(500, "") })
        assertIs<NetworkError.ServerError>(errorOf { throw HttpStatusException(503, "") })
        assertIs<NetworkError.Unknown>(errorOf { throw HttpStatusException(418, "") })
    }

    @Test
    fun maintenance503MapsToMaintenance() = runTest {
        assertIs<NetworkError.Maintenance>(errorOf { throw HttpStatusException(503, "", isMaintenance = true) })
    }

    @Test
    fun serializationFailureMapsToSerialization() = runTest {
        assertIs<NetworkError.Serialization>(errorOf { throw SerializationException("bad json") })
    }

    @Test
    fun ioFailureMapsToNoInternet() = runTest {
        assertIs<NetworkError.NoInternet>(errorOf { throw IOException("socket closed") })
    }

    @Test
    fun envelopeErrorMapsToServerError() = runTest {
        assertIs<NetworkError.ServerError>(errorOf { throw ApiEnvelopeException("empty_data") })
    }

    @Test
    fun anythingElseMapsToUnknown() = runTest {
        assertIs<NetworkError.Unknown>(errorOf { throw IllegalStateException("boom") })
    }

    @Test
    fun networkErrorsMapToUiErrors() {
        assertEquals(UiError.Offline, NetworkError.NoInternet().toUiError())
        assertEquals(UiError.Timeout, NetworkError.RequestTimeout().toUiError())
        assertEquals(UiError.Unauthorized, NetworkError.Unauthorized().toUiError())
        assertEquals(UiError.NotFound, NetworkError.NotFound().toUiError())
        assertEquals(UiError.Server, NetworkError.ServerError().toUiError())
        assertEquals(UiError.Maintenance, NetworkError.Maintenance().toUiError())
        assertEquals(UiError.Unknown, NetworkError.Serialization().toUiError())
    }
}
