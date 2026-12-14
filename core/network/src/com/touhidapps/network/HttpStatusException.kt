package com.touhidapps.network

/**
 * Thrown by the client for every non-2xx response, so [safeApiCall] can map
 * the status code to a typed [NetworkError].
 */
class HttpStatusException(
    val code: Int,
    val body: String,
    /** True for a 503 the backend marked with the maintenance header. */
    val isMaintenance: Boolean = false,
) : Exception("HTTP $code")
