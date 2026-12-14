package com.touhidapps.network

/**
 * Client-wide settings, built from `AppEnvironment` in app/shared. Nothing in
 * the app hardcodes a base URL.
 */
data class NetworkConfig(
    /** Ends with "/". Request paths are relative (no leading "/"). */
    val baseUrl: String,
    /** Turns on request/response logging. Always false in PROD. */
    val isDebug: Boolean,
    val timeoutMillis: Long = 30_000,
    val maxRetries: Int = 2,
    /** First retry waits this long, then it doubles. */
    val retryDelayMillis: Long = 1_000,
) {
    init {
        require(baseUrl.endsWith("/")) { "baseUrl must end with '/': $baseUrl" }
    }
}
