package bd.kmp.network.config

import bd.kmp.network.HttpStatusException
import io.ktor.client.HttpClient
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode

/** Relative (no leading "/") so a UAT build calls /uat/api/v1/app/config. */
internal const val APP_CONFIG_PATH = "api/v1/app/config"

class AppConfigSource(private val http: HttpClient) : AppConfigApi {

    override suspend fun fetch(client: AppConfigClient, etag: String?): AppConfigResponse {
        val response = try {
            http.get(APP_CONFIG_PATH) {
                parameter("platform", client.platform)
                parameter("build", client.build)
                client.installationId()?.let { parameter("installation_id", it) }
                etag?.let { header(HttpHeaders.IfNoneMatch, it) }
            }
        } catch (e: HttpStatusException) {
            // The shared client treats every non-2xx answer as an error.
            if (e.code == HttpStatusCode.NotModified.value) return AppConfigResponse.NotModified
            throw e
        }
        if (response.status == HttpStatusCode.NotModified) return AppConfigResponse.NotModified
        return AppConfigResponse.Fresh(body = response.bodyAsText(), etag = response.headers[HttpHeaders.ETag])
    }
}
