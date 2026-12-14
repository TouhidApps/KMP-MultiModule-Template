package bd.kmp.appstatus.data.source

import bd.kmp.appstatus.data.dto.AppStatusDto
import bd.kmp.network.ApiEnvelope

interface AppStatusApi {
    suspend fun getStatus(platform: String, build: Int, version: String, locale: String): ApiEnvelope<AppStatusDto>
}
