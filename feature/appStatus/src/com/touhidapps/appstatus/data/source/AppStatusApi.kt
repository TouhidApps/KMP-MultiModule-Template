package com.touhidapps.appstatus.data.source

import com.touhidapps.appstatus.data.dto.AppStatusDto
import com.touhidapps.network.ApiEnvelope

interface AppStatusApi {
    suspend fun getStatus(platform: String, build: Int, version: String, locale: String): ApiEnvelope<AppStatusDto>
}
