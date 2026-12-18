package bd.kmp.network.config

import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet

interface AppConfigRepository {
    /**
     * Asks the server for the current config (sending the cached `ETag`).
     * On failure the last good config stays in use and the error is returned.
     */
    suspend fun refresh(): ResultNet<AppConfig, NetworkError>
}
