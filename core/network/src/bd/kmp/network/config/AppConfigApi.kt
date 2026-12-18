package bd.kmp.network.config

/** Who is asking: the server targets switches and the app status by these. */
data class AppConfigClient(
    val platform: String,
    val build: Int,
    /** The install's UUID; without it, partially rolled-out switches are off. */
    val installationId: () -> String?,
)

sealed interface AppConfigResponse {
    /** The raw envelope, kept as text so it can be cached as is. */
    data class Fresh(val body: String, val etag: String?) : AppConfigResponse

    /** `304`: the config sent with the tag is still current. */
    data object NotModified : AppConfigResponse
}

interface AppConfigApi {
    suspend fun fetch(client: AppConfigClient, etag: String?): AppConfigResponse
}
