package bd.kmp.network

import bd.kmp.common.logging.AppLogger
import bd.kmp.common.logging.NoOpLogger
import bd.kmp.common.platform.currentAppPlatform
import io.ktor.client.HttpClient
import io.ktor.client.HttpClientConfig
import io.ktor.client.engine.HttpClientEngine
import io.ktor.client.plugins.HttpRequestRetry
import io.ktor.client.plugins.HttpRequestTimeoutException
import io.ktor.client.plugins.HttpResponseValidator
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.plugins.auth.Auth
import io.ktor.client.plugins.auth.authProvider
import io.ktor.client.plugins.auth.providers.BearerAuthProvider
import io.ktor.client.plugins.auth.providers.BearerTokens
import io.ktor.client.plugins.auth.providers.bearer
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.plugins.defaultRequest
import io.ktor.client.plugins.logging.LogLevel
import io.ktor.client.plugins.logging.Logger
import io.ktor.client.plugins.logging.Logging
import io.ktor.client.request.header
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.Url
import io.ktor.http.isSuccess
import io.ktor.serialization.kotlinx.json.json
import kotlinx.io.IOException
import kotlinx.serialization.json.Json

/** Sent on every request so the backend can target maintenance per platform. */
const val PLATFORM_HEADER = "X-App-Platform"

private const val MAX_ERROR_BODY_CHARS = 2_000

/** The JSON settings for every response: tolerant of server changes. */
val appJson = Json {
    ignoreUnknownKeys = true
    explicitNulls = false
    coerceInputValues = true
    isLenient = true
}

/**
 * The one shared [HttpClient]. Create it once in app/shared's Koin module.
 * Pass [engine] only in tests (Ktor's MockEngine); apps use the platform
 * engine from this module's dependencies.
 */
fun createHttpClient(
    config: NetworkConfig,
    tokens: TokenProvider = NoTokenProvider,
    maintenanceSignal: MaintenanceSignal = MaintenanceSignal(),
    logger: AppLogger = NoOpLogger,
    networkStatus: NetworkStatus? = null,
    engine: HttpClientEngine? = null,
): HttpClient {
    val setup: HttpClientConfig<*>.() -> Unit = {
        installAppDefaults(config, tokens, maintenanceSignal, logger)
        networkStatus?.let { install(networkStatusPlugin(it)) }
    }
    return if (engine == null) HttpClient(setup) else HttpClient(engine, setup)
}

private fun HttpClientConfig<*>.installAppDefaults(
    config: NetworkConfig,
    tokens: TokenProvider,
    maintenanceSignal: MaintenanceSignal,
    logger: AppLogger,
) {
    expectSuccess = false

    defaultRequest {
        url(config.baseUrl)
        header(HttpHeaders.Accept, ContentType.Application.Json)
        header(PLATFORM_HEADER, currentAppPlatform.apiValue)
    }

    install(ContentNegotiation) { json(appJson) }

    install(HttpTimeout) {
        connectTimeoutMillis = config.timeoutMillis
        requestTimeoutMillis = config.timeoutMillis
        socketTimeoutMillis = config.timeoutMillis
    }

    install(HttpRequestRetry) {
        maxRetries = config.maxRetries
        // Only idempotent reads are retried, and only when the server or the
        // connection failed. A 4xx or a POST is never sent twice.
        retryIf { request, response ->
            request.method.isIdempotentRead() && response.status.value in 500..599 &&
                response.headers[MaintenanceSignal.HEADER] != "1"
        }
        retryOnExceptionIf { request, cause ->
            request.method.isIdempotentRead() && cause is IOException && cause !is HttpRequestTimeoutException
        }
        delayMillis { retry -> config.retryDelayMillis * (1L shl (retry - 1).coerceAtMost(10)) }
    }

    install(Auth) {
        bearer {
            loadTokens { tokens.current()?.let { BearerTokens(it.access, it.refresh) } }
            // Ktor sends the failed request once more with the new token; a
            // second 401 is returned as is, so a refresh never loops.
            refreshTokens {
                val expired = oldTokens?.let { AuthTokens(it.accessToken, it.refreshToken) }
                tokens.refresh(expired)?.let { BearerTokens(it.access, it.refresh) }
            }
            // Never send our tokens to a third-party host.
            sendWithoutRequest { request -> request.url.host == Url(config.baseUrl).host }
        }
    }

    HttpResponseValidator {
        validateResponse { response ->
            if (response.status.isSuccess()) return@validateResponse
            val isMaintenance = response.status == HttpStatusCode.ServiceUnavailable &&
                response.headers[MaintenanceSignal.HEADER] == "1"
            if (isMaintenance) maintenanceSignal.notifyMaintenance()
            throw HttpStatusException(
                code = response.status.value,
                body = response.bodyAsText().take(MAX_ERROR_BODY_CHARS),
                isMaintenance = isMaintenance,
            )
        }
    }

    if (config.isDebug) {
        install(Logging) {
            level = LogLevel.BODY
            this.logger = object : Logger {
                override fun log(message: String) = logger.debug("Http", message)
            }
            sanitizeHeader { it == HttpHeaders.Authorization }
        }
    }
}

private fun HttpMethod.isIdempotentRead() = this == HttpMethod.Get || this == HttpMethod.Head

/**
 * Drops the tokens the client keeps in memory, so the next request reads
 * the [TokenStore] again. Call it after sign-in and sign-out.
 */
fun HttpClient.forgetCachedTokens() {
    authProvider<BearerAuthProvider>()?.clearToken()
}
