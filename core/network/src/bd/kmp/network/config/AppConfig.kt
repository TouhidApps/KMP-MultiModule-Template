package bd.kmp.network.config

import bd.kmp.common.config.RemoteConfigValues
import kotlinx.serialization.json.JsonElement

/**
 * One config from the server. [status] is left as JSON for feature/appStatus,
 * which owns the maintenance and update models.
 */
data class AppConfig(
    val values: RemoteConfigValues,
    val status: JsonElement?,
)
