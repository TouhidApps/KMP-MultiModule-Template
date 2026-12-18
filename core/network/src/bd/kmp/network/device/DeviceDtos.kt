package bd.kmp.network.device

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** Body of `POST api/v1/devices` (docs/features/devices.md). Nulls are left out. */
@Serializable
data class DeviceCheckInDto(
    @SerialName("installationId") val installationId: String,
    @SerialName("platform") val platform: String,
    @SerialName("appVersion") val appVersion: String,
    @SerialName("build") val build: Int,
    @SerialName("osVersion") val osVersion: String? = null,
    @SerialName("model") val model: String? = null,
    @SerialName("locale") val locale: String? = null,
    @SerialName("pushToken") val pushToken: String? = null,
    @SerialName("testBuild") val testBuild: Boolean = false,
)

@Serializable
data class DeviceDto(
    @SerialName("id") val id: String? = null,
    @SerialName("signedIn") val signedIn: Boolean = false,
    @SerialName("pushEnabled") val pushEnabled: Boolean = false,
    @SerialName("testDevice") val testDevice: Boolean = false,
)
