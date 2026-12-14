package bd.kmp.appstatus.domain.repository

import bd.kmp.appstatus.domain.model.AppStatus
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet

interface AppStatusRepository {
    /** Fresh status from the server, or a usable cached one when the call fails. */
    suspend fun check(): ResultNet<AppStatus, NetworkError>
}
