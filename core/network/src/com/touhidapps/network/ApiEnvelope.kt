package com.touhidapps.network

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** The backend's common response shape: `{ "data": ..., "error": ... }`. */
@Serializable
data class ApiEnvelope<T>(
    @SerialName("data") val data: T? = null,
    @SerialName("error") val error: ApiErrorDto? = null,
)

@Serializable
data class ApiErrorDto(
    @SerialName("code") val code: String? = null,
    @SerialName("message") val message: String? = null,
)

/** The envelope had no data. [safeApiCall] maps it to [NetworkError.ServerError]. */
class ApiEnvelopeException(val code: String) : Exception(code)

fun <T> ApiEnvelope<T>.requireData(): T =
    data ?: throw ApiEnvelopeException(error?.code ?: "empty_data")
