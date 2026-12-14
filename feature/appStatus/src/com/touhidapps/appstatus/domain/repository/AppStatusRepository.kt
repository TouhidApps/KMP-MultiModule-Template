package com.touhidapps.appstatus.domain.repository

import com.touhidapps.appstatus.domain.model.AppStatus
import com.touhidapps.network.NetworkError
import com.touhidapps.network.ResultNet

interface AppStatusRepository {
    /** Fresh status from the server, or a usable cached one when the call fails. */
    suspend fun check(): ResultNet<AppStatus, NetworkError>
}
