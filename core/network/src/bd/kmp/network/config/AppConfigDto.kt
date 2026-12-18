package bd.kmp.network.config

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

/** `data` of `GET api/v1/app/config`. Settings stay raw JSON until [toValues] types them. */
@Serializable
data class AppConfigDto(
    @SerialName("settings") val settings: Map<String, JsonElement> = emptyMap(),
    @SerialName("features") val features: Map<String, Boolean> = emptyMap(),
    /** The same shape as `GET api/v1/app/status`; feature/appStatus reads it. */
    @SerialName("status") val status: JsonElement? = null,
    @SerialName("serverTime") val serverTime: String? = null,
)
