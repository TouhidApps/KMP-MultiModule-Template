package bd.kmp.network.config

import bd.kmp.common.config.RemoteConfig
import bd.kmp.common.config.RemoteConfigValues
import bd.kmp.network.ApiEnvelope
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.appJson
import bd.kmp.network.requireData
import bd.kmp.network.safeApiCall
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * The one call for remote config (docs/features/remote-config.md). It is also
 * the app's [RemoteConfig]: [values] starts with the cached config and
 * follows every successful [refresh].
 */
class AppConfigRepositoryImpl(
    private val api: AppConfigApi,
    private val cache: AppConfigCache,
    private val client: AppConfigClient,
) : AppConfigRepository, RemoteConfig {

    private class Known(val etag: String?, val config: AppConfig)

    private val mutex = Mutex()
    private var known: Known? = cache.load()?.let { saved -> decodeOrNull(saved.body)?.let { Known(saved.etag, it) } }

    private val _values = MutableStateFlow(known?.config?.values)
    override val values: StateFlow<RemoteConfigValues?> = _values.asStateFlow()

    override suspend fun refresh(): ResultNet<AppConfig, NetworkError> = mutex.withLock {
        val result = safeApiCall {
            val last = known
            when (val response = api.fetch(client, etag = last?.etag)) {
                AppConfigResponse.NotModified -> checkNotNull(last) { "304 without a cached config" }.config
                is AppConfigResponse.Fresh -> decode(response.body).also { config ->
                    known = Known(response.etag, config)
                    cache.save(CachedAppConfig(response.etag, response.body))
                }
            }
        }
        if (result is ResultNet.Success) _values.value = result.data.values
        result
    }

    private fun decode(body: String): AppConfig =
        appJson.decodeFromString<ApiEnvelope<AppConfigDto>>(body).requireData().toDomain()

    private fun decodeOrNull(body: String): AppConfig? = runCatching { decode(body) }.getOrNull()
}
