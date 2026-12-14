package bd.kmp.appstatus.data.source

import bd.kmp.appstatus.data.dto.AppStatusDto
import bd.kmp.network.ApiEnvelope
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.get
import io.ktor.client.request.parameter

class AppStatusSource(private val client: HttpClient) : AppStatusApi {

    override suspend fun getStatus(
        platform: String,
        build: Int,
        version: String,
        locale: String,
    ): ApiEnvelope<AppStatusDto> =
        client.get(ApiUrls.APP_STATUS) {
            parameter("platform", platform)
            parameter("build", build)
            parameter("version", version)
            parameter("locale", locale)
        }.body()
}
